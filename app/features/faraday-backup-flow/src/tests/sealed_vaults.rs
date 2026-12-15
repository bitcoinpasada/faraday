//! What a vault of the plan was sealed as (`main`'s `flow_sealed`): recorded only for a vault that
//! holds the key, and kept over a later lock.

use faraday_app_test::TestView;
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{self, SealedCopy};
use faraday_kernel::{Carried, Notice, StepFlow};
use faraday_keys::vault::OpenVaults;
use faraday_text::Text;

use crate::BackupFlow;
use crate::kind::{Kind, Step};
use crate::sticks::Subject;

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
fn after_a_lock(mut f: BackupFlow, salt: Option<[u8; 32]>) -> BackupFlow {
    let sealed = salt.map(|salt| SealedCopy {
        name: Text::of("a.kdbx"),
        sha: [3; 32],
        vault: Some(salt),
    });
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
