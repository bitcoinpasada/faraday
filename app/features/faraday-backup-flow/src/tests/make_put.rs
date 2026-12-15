//! The vault owner's answer to the key's write into the plan's vaults (`docs/BACKUP-FLOW.md`
//! §4.4, §15.8): all or none, so a refused write leaves the key made in no vault and names the
//! vault that refused, and a write into every vault moves the flow on to its lock.

use faraday_app_test::TestView;
use faraday_kernel::vaults::{PutEveryRefused, PutRefusal};
use faraday_kernel::{StepFlow, Ticket};
use faraday_text::Text;

use crate::kind::{Kind, Step};
use crate::make::{Asked, MakeWhy};
use crate::sticks::Subject;
use crate::{BackupFlow, Own};

/// A GPG key flow at Make, its key made and waiting for its write into Vault 1: the ticket of
/// an ask given up, and the ticket the write is answered under.
fn waiting_for_the_write() -> (BackupFlow, Ticket, Ticket) {
    let mut f = BackupFlow::new(Kind::Gpg);
    f.step = Step::Make;
    let given_up = f.live.wait.begin();
    let ticket = f.live.wait.begin();
    f.live.asked = Some(Asked {
        now: 1_700_000_000,
        user_id: Text::of("Test"),
        expiry: 0,
        into: vec![0],
        subject: Some(Subject {
            id: Text::of("AB12"),
            name: Text::of("Test"),
        }),
    });
    (f, given_up, ticket)
}

fn answer(f: &mut BackupFlow, ticket: Ticket, put: Result<(), PutEveryRefused>) {
    let view = TestView::device();
    let _ = f.own(Own::Put(ticket, put), &view.ctx());
}

/// Invariant: a write of the made key that a vault refused leaves the key made in no vault: the flow stays at Make, nothing is made, and the vault that refused is named with why.
/// Regression: A key half written would count as made in every vault, and the lock would seal vaults that never took it.
/// Owner: app
#[test]
fn a_refused_write_leaves_the_key_in_no_vault() {
    let (mut f, _, ticket) = waiting_for_the_write();
    let refused = PutEveryRefused {
        vault: Text::of("Vault file"),
        why: PutRefusal::NoRoom,
    };
    answer(&mut f, ticket, Err(refused));
    assert!(!f.made, "nothing is made");
    assert!(f.made_in.is_empty() && f.subject.is_none());
    assert_eq!(f.step, Step::Make);
    assert!(
        f.live.asked.is_none() && !f.live.wait.live(),
        "Make may be pressed again"
    );
    assert!(matches!(
        &f.live.make_why,
        Some(MakeWhy::Refused(r)) if r.why == PutRefusal::NoRoom && r.vault.as_str() == "Vault file"
    ));
}

/// Invariant: a write of the made key into every vault makes the key, in those vaults, known by its subject, and moves the flow on to its Lock card; an answer to an earlier ask changes nothing.
/// Regression: The key went into the vaults and the flow stayed at Make, or a late answer of an ask given up made the key.
/// Owner: app
#[test]
fn a_write_into_every_vault_moves_the_flow_to_the_lock() {
    let (mut f, given_up, ticket) = waiting_for_the_write();
    answer(&mut f, given_up, Ok(()));
    assert!(!f.made, "a late answer makes nothing");
    answer(&mut f, ticket, Ok(()));
    assert!(f.made);
    assert_eq!(f.made_in, vec![0]);
    assert_eq!(f.subject.as_ref().map(|s| s.id.as_str()), Some("AB12"));
    assert_eq!(f.step, Step::Lock);
}
