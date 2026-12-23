//! Home's job of a vault changed since it was written, from Files' vault files and the hashes
//! taken of them: `main`'s rule, worked out in one place (`vaults::currency`).

use faraday_app_test::TestView;
use faraday_kernel::FileId;
use faraday_kernel::session::FileKind;
use faraday_kernel::vaults::Standing;
use faraday_port::storage::{Sha256, StickId};
use faraday_stick_visit::{Receipt, Receipted};
use faraday_text::Text;

use crate::jobs::changed_vault;

/// The first file of the Inbox, as a vault open from it names it.
const FIRST: u32 = 100;

fn standing(changed: bool) -> Standing {
    Standing {
        changed,
        changes: u32::from(changed),
        ..Standing::default()
    }
}

/// A write to `Stick` that wrote `name` with these bytes' hash.
fn wrote(name: &str, sha: [u8; 32]) -> Receipt {
    Receipt {
        ticket: Some(1),
        stick: StickId(Text::of("stick")),
        label: Text::of("Stick"),
        at: None,
        files: vec![Receipted {
            name: Text::of(name),
            sha: Some(Sha256(sha)),
            failed: None,
        }],
        by_flow: false,
    }
}

/// What Home's job names, for a vault file `a.kdbx` in the Inbox, open or not and changed or not,
/// whose bytes hash to `sha`, against the last write.
fn named(open: Option<bool>, sha: [u8; 32], receipt: Option<&Receipt>) -> Option<String> {
    let mut view = TestView::device().with_inbox_file("a.kdbx", FileKind::Vault);
    view = view.with_vault_file_sha(FileId::minted(FIRST), sha);
    if let Some(changed) = open {
        view = view
            .with_open_vaults(&["Savings vault"])
            .with_vault_standings(vec![standing(changed)]);
    }
    let cx = view.ctx();
    changed_vault(&cx.view, receipt).map(|t| t.as_str().to_string())
}

/// Invariant: A vault file is changed since it was written by `main`'s rule: one the last write wrote is changed when its vault has changes or its bytes are not those written; any other, in the Inbox, when its open vault has changes; one in the Outbox that no write took was never written, which is no job; a locked file nothing wrote is never changed.
/// Regression: Home's Write job read only whether an open vault had changes whose file a stick holds, so a vault changed since a write was missed once its file was no stick's, and a file replaced after a write was never noticed.
/// Owner: app
#[test]
fn a_vault_file_is_changed_since_it_was_written_by_mains_rule() {
    let (old, new) = ([1u8; 32], [2u8; 32]);
    let written = wrote("a.kdbx", old);
    // Open with changes: a job, by the name the vault shows; open with none: nothing.
    assert_eq!(
        named(Some(true), old, None).as_deref(),
        Some("Savings vault")
    );
    assert_eq!(named(Some(false), old, None), None);
    // Written by the last write: unchanged as written is current, changes or other bytes are a job.
    assert_eq!(named(Some(false), old, Some(&written)), None);
    assert!(named(Some(true), old, Some(&written)).is_some());
    assert!(named(Some(false), new, Some(&written)).is_some());
    // Locked: nothing wrote it, nothing changed; one the last write wrote with other bytes is.
    assert_eq!(named(None, new, None), None);
    assert_eq!(named(None, old, Some(&written)), None);
    assert_eq!(
        named(None, new, Some(&written)).as_deref(),
        Some("a.kdbx"),
        "a locked file is named by its file"
    );
    // A write of another name says nothing of it.
    assert_eq!(named(None, new, Some(&wrote("b.kdbx", old))), None);
}

/// Invariant: A vault opened from a file in the Outbox that no write took holds the only copy: it was never written, so Home has no job of it changed since a write.
/// Regression: Home's Write job named a vault whose file was still to be written, which Files' Write already offers.
/// Owner: app
#[test]
fn a_vault_in_the_outbox_never_written_is_no_job() {
    let view = TestView::device()
        .with_outbox_vault("a.kdbx")
        .with_open_vault_from_outbox("a.kdbx")
        .with_vault_standings(vec![standing(true)]);
    let cx = view.ctx();
    assert_eq!(changed_vault(&cx.view, None), None);
}
