//! What a vault of the plan was sealed as (`main`'s `flow_sealed`): recorded only for a vault that
//! holds the key, and kept over a later lock.

use faraday_app_test::TestView;
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{self, Part, SealedCopy, key_token, plan_token, wallet_token};
use faraday_kernel::{Carried, Notice, StepFlow};
use faraday_keys::vault::OpenVaults;
use faraday_plan::text::plan_digest;
use faraday_plan::{At, What};
use faraday_text::Text;

use crate::BackupFlow;
use crate::kind::{Kind, Step};
use crate::sticks::{Lack, Problem, Subject};
use crate::tests::plan_after_lock::{SEEDS, answers, at_lock, past_the_lock, written};

/// The vault owner with `open` open, after a lock that sealed `sealed`.
struct Owner {
    open: OpenVaults,
    sealed: Vec<SealedCopy>,
}

impl vaults::Read for Owner {
    fn open(&self) -> &OpenVaults {
        &self.open
    }

    fn current(&self) -> Option<faraday_keys::vault::VaultId> {
        None
    }

    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }

    fn sealed_at_lock(&self) -> Vec<SealedCopy> {
        self.sealed.clone()
    }
}

/// A GPG key made in Vault 1, known by its identifier `salt`, at the Lock card.
fn made_in(salt: [u8; 32]) -> BackupFlow {
    let mut f = BackupFlow::new(Kind::Gpg);
    f.made = true;
    f.made_in = vec![0];
    f.subject = Some(Subject {
        id: Text::of("AB12"),
        name: Text::of("Test"),
    });
    f.plan.vaults[0].salt = Some(salt);
    f.step = Step::Lock;
    f
}

/// The next start after `f` was carried over a lock that sealed the vault `salt`, or nothing.
fn after_a_lock(f: BackupFlow, salt: Option<[u8; 32]>) -> BackupFlow {
    after_a_lock_of(f, salt.map(|salt| copy(salt, None)))
}

/// A file of vault `salt` a lock wrote, holding `holds`.
fn copy(salt: [u8; 32], holds: Option<Vec<Text>>) -> SealedCopy {
    SealedCopy {
        name: Text::of("a.kdbx"),
        sha: [3; 32],
        vault: Some(salt),
        holds,
    }
}

/// The next start after `f` was carried over a lock that wrote `sealed`.
fn after_a_lock_of(mut f: BackupFlow, sealed: Option<SealedCopy>) -> BackupFlow {
    let view = TestView::device().with_vaults(Box::new(Owner {
        open: OpenVaults::default(),
        sealed: sealed.into_iter().collect(),
    }));
    let mut carried = Carried::empty();
    f.carry(&mut carried);
    BackupFlow::start(&mut carried, &view.ctx()).0
}

/// Invariant: A flow whose key's vault the lock sealed opens on Write at the next start, and on Write again after a second lock that sealed nothing.
/// Regression: What the lock sealed was not kept with the flow, so a start found the vault not sealed and went back to Vaults to add the key again.
/// Owner: app
#[test]
fn write_is_kept_over_a_second_lock() {
    let f = after_a_lock(made_in([9; 32]), Some([9; 32]));
    assert_eq!(f.step, Step::Write);
    let f = after_a_lock(f, None);
    assert_eq!(f.step, Step::Write);
}

/// Invariant: A vault the key was deleted from before the lock is no copy of the key: the flow comes back on Vaults, where the key is put in again, and not on Write.
/// Regression: Every vault the key was once put in would count as holding it when it was sealed, and be written as the key's backup.
/// Owner: app
#[test]
fn a_vault_the_key_was_deleted_from_is_not_written() {
    let (open, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    let salt = open.vault_id(id).expect("its identifier");
    let view = TestView::device().with_vaults(Box::new(Owner {
        open,
        sealed: Vec::new(),
    }));
    let mut f = made_in(salt);
    let edited = Changed::Vaults(vaults::Changed::Edited(id));
    let _ = f.notice(&Notice::Shared(&edited), &view.ctx());
    let f = after_a_lock(f, Some(salt));
    assert_eq!(f.step, Step::Vaults);
}

/// What the first stick of `f` cannot be written for: the vault, and what it lacks where known.
fn refused(f: &BackupFlow) -> Option<(usize, Option<Part>)> {
    match f.sends(0, &TestView::device().ctx().view) {
        Ok(_) => None,
        Err(Problem::NotWhole(v, lack)) => Some((
            v,
            lack.map(|l| match l {
                Lack::Need(n) => n.part,
                Lack::Holds(part) => part,
            }),
        )),
        Err(other) => panic!("another refusal: {other:?}"),
    }
}

/// Invariant: A wallet's vault locked without a key the plan puts in it is written to no stick, one written before counts as not written, and it can be written again once a lock seals it whole.
/// Regression: The stick took the vault by its name alone and counted as written, and the held key was released with no backup holding it.
/// Owner: app
#[test]
fn a_wallets_vault_sealed_without_a_key_is_not_written() {
    let same = "ab".repeat(16);
    let plan = plan_digest(&answers(at_lock()).to_text(), &SEEDS.map(Text::of));
    let public = || vec![wallet_token(&same), plan_token(&same, &plan)];
    let whole = || {
        let mut holds = public();
        holds.push(key_token(SEEDS[0], false));
        copy([9; 32], Some(holds))
    };
    let bare = copy([9; 32], Some(public()));

    let f = written(after_a_lock_of(past_the_lock(|_| {}), Some(whole())));
    assert_eq!(refused(&f), None);

    let f = after_a_lock_of(f, Some(bare));
    assert_eq!(f.step, Step::Write);
    assert!(f.slots[0].written.is_none());
    assert_eq!(refused(&f), Some((0, Some(Part::Seed(0)))));

    // The next lock seals nothing: the vault is no more whole for it.
    let f = after_a_lock_of(f, None);
    assert_eq!(refused(&f), Some((0, None)));

    let f = after_a_lock_of(f, Some(whole()));
    assert_eq!(refused(&f), None);
}

/// Invariant: A wallet's vault locked with a seed only another vault of the plan is to hold is written to no stick, and it can be written once a lock seals it without that seed.
/// Regression: Only what the file lacked was asked, so a seed put into the vault after Lock and write went onto its stick beside the first, enough to spend with, and the backup read done.
/// Owner: app
#[test]
fn a_wallets_vault_sealed_with_anothers_seed_is_not_written() {
    let same = "ab".repeat(16);
    let map = || {
        let mut map = at_lock();
        map.push((At::Vault(1), vec![What::Seed(1)]));
        map.push((At::Stick(1, 0), vec![What::VaultStick(1)]));
        map
    };
    let plan = plan_digest(&answers(map()).to_text(), &SEEDS.map(Text::of));
    let holds = |more: Option<Text>| {
        let own = key_token(SEEDS[0], false);
        let all = [wallet_token(&same), plan_token(&same, &plan), own];
        copy([9; 32], Some(all.into_iter().chain(more).collect()))
    };
    let begun = || past_the_lock(|h| h.answers = answers(map()));
    let f = after_a_lock_of(begun(), Some(holds(Some(key_token(SEEDS[1], false)))));
    assert_eq!(refused(&f), Some((0, Some(Part::Seed(1)))));
    let f = after_a_lock_of(f, Some(holds(None)));
    assert_eq!(refused(&f), None);
}

/// Invariant: A file of a wallet's vault whose contents were not read is not written as the backup.
/// Regression: A vault nobody looked into counted as holding everything the plan puts in it.
/// Owner: app
#[test]
fn a_wallets_vault_that_was_not_read_is_not_written() {
    let f = after_a_lock_of(past_the_lock(|_| {}), Some(copy([9; 32], None)));
    assert_eq!(refused(&f), Some((0, None)));
}
