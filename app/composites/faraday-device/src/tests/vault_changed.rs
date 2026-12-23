//! Home's job of a vault changed since it was written, from Files' vault files and the hashes
//! taken of them: `main`'s rule, worked out in one place (`vaults::currency`).

use faraday_app_test::TestView;
use faraday_kernel::FileId;
use faraday_kernel::session::FileKind;
use faraday_kernel::vaults::{self, Currency, Standing};
use faraday_kernel::{Carried, Feature};
use faraday_port::storage::{Sha256, StickId};
use faraday_stick_visit::{Receipt, Receipted};
use faraday_text::Text;

use crate::Device;
use crate::jobs::{changed_vault, visit_of};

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

/// Invariant: The Backups page is told where each vault file stands: one waiting in the Outbox was never written, and once the last write wrote it, it is current on that stick, with that write's label and time and each file it wrote; a file that failed is not said to be there.
/// Regression: The page was told nothing of the last visit, so a vault only in the Outbox read as unchanged and fine.
/// Owner: app
#[test]
fn the_backups_page_is_told_what_the_last_visit_wrote() {
    let sha = [1u8; 32];
    let file = FileId::minted(0);
    let view = TestView::device()
        .with_outbox_vault("a.kdbx")
        .with_vault_file_sha(file, sha);
    let cx = view.ctx();
    let state = Device::start(&mut Carried::empty(), &cx).0;
    let before = state.visit(&cx.view);
    assert!(before.receipt.is_none());
    assert_eq!(before.files, [(file, Currency::NeverWritten)]);

    let mut written = wrote("a.kdbx", sha);
    written.at = Some(60);
    written.files.push(Receipted {
        name: Text::of("b.txt"),
        sha: Some(Sha256([2; 32])),
        failed: Some(faraday_stick_visit::Why::NoRoom),
    });
    let after = visit_of(&cx.view, Some(&written));
    assert_eq!(after.files, [(file, Currency::Current(Text::of("Stick")))]);
    let receipt = after.receipt.expect("the last write's");
    assert_eq!((receipt.label.as_str(), receipt.time), ("Stick", Some(60)));
    assert_eq!(receipt.files, [(Text::of("a.kdbx"), true)]);
}

/// A vault with changes not sealed, open from the second of the two files of the Inbox, both seen
/// to be copies of it, the first on a stick as it is.
struct TwoCopies {
    none: faraday_kernel::shared::Empty,
    names: [Text; 1],
    sources: [FileId; 1],
    standings: [Standing; 1],
    stick: Text,
}

impl vaults::Read for TwoCopies {
    fn open(&self) -> &faraday_keys::vault::OpenVaults {
        vaults::Read::open(&self.none)
    }
    fn current(&self) -> Option<faraday_keys::vault::VaultId> {
        None
    }
    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
    fn open_names(&self) -> &[Text] {
        &self.names
    }
    fn open_sources(&self) -> &[FileId] {
        &self.sources
    }
    fn open_at(&self, _file: FileId) -> Option<usize> {
        Some(0)
    }
    fn standings(&self) -> &[Standing] {
        &self.standings
    }
    fn file_on_stick(&self, file: FileId) -> Option<&Text> {
        (file == FileId::minted(FIRST)).then_some(&self.stick)
    }
}

/// Invariant: While an open vault holds changes not sealed, no copy of it in Files reads as current or unchanged, whichever copy it was opened from, and Home names the vault once by the name it shows.
/// Regression: Only the file the vault was opened from read as changed, so an older copy of it read as current on its stick while the seed just put in was in no file.
/// Owner: app
#[test]
fn no_copy_of_a_vault_with_changes_reads_as_current() {
    let view = TestView::device()
        .with_inbox_file("a.kdbx", FileKind::Vault)
        .with_inbox_file("a-2.kdbx", FileKind::Vault)
        .with_vaults(Box::new(TwoCopies {
            none: faraday_kernel::shared::Empty::new(),
            names: [Text::of("Savings vault")],
            sources: [FileId::minted(FIRST + 1)],
            standings: [standing(true)],
            stick: Text::of("Stick"),
        }));
    let cx = view.ctx();
    let stands = visit_of(&cx.view, None).files;
    assert_eq!(stands.len(), 2);
    assert!(stands.iter().all(|(_, c)| *c == Currency::Changed));
    assert_eq!(
        changed_vault(&cx.view, None).as_deref(),
        Some("Savings vault")
    );
}
