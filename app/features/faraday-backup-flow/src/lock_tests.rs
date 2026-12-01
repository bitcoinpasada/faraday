//! The Lock card's lists of what the lock keeps and what it wipes.

use faraday_app_test::TestView;
use faraday_kernel::vaults::LockBlock;
use faraday_organisms::content::Block;
use faraday_present::ShowFlow;
use faraday_testkit::test_seeds;
use faraday_text::Text;

use crate::BackupFlow;
use crate::kind::{Kind, Step};
use crate::sticks::{Subject, Written};

fn written() -> Written {
    Written {
        stick: Text::of("s"),
        label: Text::of("USB1"),
        serial: None,
        time: None,
        files: Vec::new(),
    }
}

/// A made key at the Lock card, `of` places asked for and `done` of them written.
fn made(name: &str, of: usize, done: usize) -> BackupFlow {
    let mut f = BackupFlow::new(Kind::Gpg);
    f.plan.places = vec![vec![0]; of];
    f.sync_slots();
    f.step = Step::Lock;
    f.made = true;
    f.subject = Some(Subject {
        id: Text::of("00"),
        name: Text::of(name),
    });
    for slot in f.slots.iter_mut().take(done) {
        slot.written = Some(written());
    }
    f
}

/// The card's blocks as the lines a person reads: a heading, a line, or a line in the error colour.
fn lines(f: &BackupFlow, tv: &TestView) -> Vec<String> {
    tv.showing(|view, show| {
        f.card(view, show)
            .0
            .into_iter()
            .filter_map(|block| match block {
                Block::Heading(t) => Some(t.as_str().to_owned()),
                Block::Fact { label, .. } => Some(label.as_str().to_owned()),
                Block::Lost(c) => Some(format!("lost:{}", c.text.as_str())),
                _ => None,
            })
            .collect()
    })
}

fn list_of(f: &BackupFlow, tv: &TestView) -> crate::lock_list::LockList {
    tv.showing(|view, show| f.lock_list(view, show.strings()))
}

/// Invariant: A backup made and not yet written to every place, the one on screen and each beside it, is listed under Kept with how many places are written, and a finished one or one not made is not listed.
/// Regression: The Lock card listed nothing it kept, so a person could not tell a lock would carry a backup waiting to be written; or it listed a finished backup.
/// Owner: app
#[test]
fn a_backup_waiting_to_be_written_is_listed_as_kept_and_a_finished_one_is_not() {
    let v = TestView::device();
    let mut f = made("Work key", 2, 1);
    f.beside.push(made("Boot key", 3, 0));
    f.beside.push(made("Done key", 2, 2));
    f.beside.push(BackupFlow::new(Kind::SecureBoot));
    let list = list_of(&f, &v);
    assert_eq!(
        list.kept
            .iter()
            .map(|t| t.as_str().to_owned())
            .collect::<Vec<_>>(),
        vec![
            "Backup of Work key: written to 1 of 2 places",
            "Backup of Boot key: written to 0 of 3 places"
        ]
    );
    assert!(list.wiped.is_empty());
}

/// Invariant: A key loaded and kept nowhere else is listed under what is wiped, first and in the error colour on the card, under the heading, and the card lists nothing when the session holds nothing and no backup waits.
/// Regression: The key was left off the list or drawn like a line that loses nothing, so the lock wiped the only copy unseen; or headings were drawn over empty lists.
/// Owner: app
#[test]
fn a_key_with_no_other_copy_is_listed_in_the_error_colour_and_an_empty_session_lists_nothing() {
    let seed = test_seeds()[0];
    let v = TestView::device().with_key(seed);
    let f = made("Work key", 2, 0);
    let got = lines(&f, &v);
    let at = got
        .iter()
        .position(|l| l == "Wiped from memory")
        .expect("the wiped heading");
    assert_eq!(
        got[at + 1],
        format!("lost:{} \u{b7} nowhere else", seed.name)
    );
    let g = made("Done key", 2, 2);
    let empty = TestView::device();
    let got = lines(&g, &empty);
    assert!(got.iter().all(|l| l != "Kept" && l != "Wiped from memory"));
}

/// Invariant: A file waiting for the stick is listed as kept with its count, a key held until its backup is written and a vault whose changes the lock would lose are listed as wiped in the error colour, and a vault only short of memory, which the lock tries again, is not.
/// Regression: The lock sheet lost a vault's changes or a held key's end with no line on the card, or named a vault that loses nothing.
/// Owner: app
#[test]
fn files_held_keys_and_vaults_that_would_be_lost_are_listed_as_they_are_so() {
    let block = |name: &str, over, short| LockBlock {
        name: Text::of(name),
        over,
        short,
        moved: None,
    };
    let v = TestView::device()
        .with_outbox_named("a.txt")
        .with_outbox_named("b.txt")
        .with_held_key()
        .with_vault_seal(
            vec![
                block("a.kdbx", Some(12), None),
                block("b.kdbx", None, Some(300)),
            ],
            5,
        );
    let f = made("Work key", 1, 0);
    let list = list_of(&f, &v);
    assert!(list.kept.iter().any(|t| t.as_str().starts_with("2 files ")));
    assert!(list.wiped.iter().all(|w| w.nowhere));
    assert!(
        list.wiped
            .iter()
            .any(|w| w.line.as_str().starts_with("a.kdbx \u{b7} "))
    );
    assert!(
        list.wiped
            .iter()
            .all(|w| !w.line.as_str().starts_with("b.kdbx"))
    );
    assert_eq!(list.wiped.len(), 2, "the held key and the vault only");
}
