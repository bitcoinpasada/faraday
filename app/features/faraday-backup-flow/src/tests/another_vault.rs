//! The Vaults card's file that is another vault, and Use another stick.

use faraday_app_test::TestView;
use faraday_kernel::feature::UnlockAnswer;
use faraday_port::storage::StickMake;
use faraday_text::Text;

use crate::kind::{Kind, Step};
use crate::sticks::{Bound, Confirm};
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

/// Invariant: Where the plan does not know the vault yet, a file that is another vault stands under its line with both ways on that need no passphrase, A new vault beside it and Use another stick; I do not have its passphrase pressed again puts them away and keeps the file.
/// Regression: The row offered only the same files again, so the ways on were reached by taking a file known to be wrong a second time.
/// Owner: app
#[test]
fn a_wrong_file_for_a_vault_not_known_yet_offers_the_ways_on() {
    let view = TestView::device();
    let mut f = trying();
    f.plan.vaults[0].salt = None;
    f.live.unlocking = Some(0);
    f.unlocked(0, Err(UnlockAnswer::Another), &view.ctx().view);
    assert!(f.live.not_it.is_some() && f.without_passphrase(0));
    f.no_passphrase(0);
    assert!(!f.without_passphrase(0), "put away");
    assert_eq!(f.vault_file(0).map(Text::as_str), Some("other.kdbx"));
    f.no_passphrase(0);
    assert!(f.without_passphrase(0), "offered again");
}

/// A stick named at Bring in the sticks.
pub(super) fn bound(label: &str) -> Bound {
    Bound {
        label: Text::of(label),
        make: StickMake::default(),
        serial: Some(7),
        listing: Vec::new(),
        vaults: Vec::new(),
        free: None,
        at: None,
        confirm: Confirm::Tap,
        picks: Vec::new(),
        declined: Vec::new(),
        boot: false,
    }
}

/// Invariant: Use another stick, under I do not have its passphrase, goes back to Bring in the sticks with the vault an existing one with no file: the stick of its place is let go and the stick of another vault's place stays. Without I do not have its passphrase pressed it does nothing.
/// Regression: The stick stayed the vault's, so no other could be brought in for it; or every stick was let go and had to be brought in again.
/// Owner: app
#[test]
fn use_another_stick_lets_go_of_that_vaults_stick_alone() {
    let vault = |file| VaultPlan {
        existing: true,
        file: Some(Text::of(file)),
        ..VaultPlan::default()
    };
    let plan = Plan {
        places: vec![vec![0], vec![1]],
        vaults: vec![vault("a.kdbx"), vault("b.kdbx")],
        ..Plan::default()
    };
    let mut f = BackupFlow::with_plan(Kind::Gpg, plan);
    f.step = Step::Vaults;
    assert_eq!(f.slots.len(), 2);
    f.slots[0].bound = Some(bound("A"));
    f.slots[1].bound = Some(bound("B"));
    f.another_stick(0);
    assert_eq!(f.step, Step::Vaults, "not offered yet");
    f.no_passphrase(0);
    f.another_stick(0);
    assert_eq!(f.step, Step::Sticks);
    let left: Vec<_> = f.slots.iter().map(|s| s.bound.is_some()).collect();
    assert_eq!(left, [false, true], "the other vault's stick stays");
    assert!(f.plan.vaults[0].existing && !f.plan.vaults[0].found());
    assert!(f.plan.vaults[1].found());
}
