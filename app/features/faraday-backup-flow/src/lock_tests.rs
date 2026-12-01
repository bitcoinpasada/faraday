//! The Lock card's lists of what the lock keeps and what it wipes.

use faraday_app_test::TestView;
use faraday_kernel::vaults::LockBlock;
use faraday_organisms::content::Block;
use faraday_present::ShowFlow;
use faraday_testkit::{kits, test_seeds};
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

/// Invariant: A file waiting for the stick is listed as kept with its count, and a vault whose changes the lock would lose is listed as wiped in the error colour, with the wait for randomness the seals share; a vault only short of memory, which the lock tries again, is not.
/// Regression: The lock sheet lost a vault's changes with no line on the card, or named a vault that loses nothing.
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
    assert_eq!(
        list.wiped.len(),
        2,
        "the vault and the wait for randomness only"
    );
}

fn wiped_of(f: &BackupFlow, tv: &TestView) -> Vec<(String, bool)> {
    list_of(f, tv)
        .wiped
        .into_iter()
        .map(|w| (w.line.as_str().to_owned(), w.nowhere))
        .collect()
}

/// Invariant: A wallet loaded from a vault reads as kept in a vault only while an open vault still holds a record of it; once its record is deleted or moved out it reads as kept nowhere else, in the error colour.
/// Regression: A wallet whose record was deleted from its vault still read "in Home", and a lock wiped the only copy.
/// Owner: app
#[test]
fn a_wallet_whose_vault_record_is_gone_is_listed_as_kept_nowhere_else() {
    let kit = kits()[0].clone();
    let name = kit.name;
    let f = made("Work key", 2, 0);
    let held = TestView::device()
        .with_loaded_wallet_from_vault(kit.clone(), "Home")
        .with_vault_holding("Home", &[0], &[]);
    assert_eq!(
        wiped_of(&f, &held),
        vec![(format!("{name} \u{b7} in Home"), false)]
    );
    let deleted = TestView::device().with_loaded_wallet_from_vault(kit, "Home");
    assert_eq!(
        wiped_of(&f, &deleted),
        vec![(format!("{name} \u{b7} nowhere else"), true)]
    );
}

/// Invariant: A key loaded from an open vault reads as kept in that vault and not in the error colour; a key no open vault holds reads as kept nowhere else and comes first.
/// Regression: Every key loaded from a vault read "nowhere else" in red, so the one key made here was lost among them.
/// Owner: app
#[test]
fn a_key_an_open_vault_holds_is_listed_in_that_vault_and_only_one_in_none_is_red() {
    let seeds = test_seeds();
    let v = TestView::device()
        .with_key(seeds[0])
        .with_key(seeds[1])
        .with_vault_holding("Home", &[], &[0]);
    let f = made("Work key", 2, 0);
    assert_eq!(
        wiped_of(&f, &v),
        vec![
            (format!("{} \u{b7} nowhere else", seeds[1].name), true),
            (format!("{} \u{b7} in Home", seeds[0].name), false),
        ]
    );
}

/// Invariant: A key held for its backup, whichever feature made it, is listed under what is wiped by its own line only; the card never says Make a new wallet ends, which nothing the session holds can tell is under way.
/// Regression: A key made in New key listed "Make a new wallet · ends" beside its own line with no Make a new wallet started.
/// Owner: app
#[test]
fn a_held_key_is_not_said_to_end_a_make_a_new_wallet_that_is_not_under_way() {
    let seed = test_seeds()[0];
    let v = TestView::device().with_key(seed).with_held_key();
    let f = made("Work key", 2, 0);
    assert_eq!(
        wiped_of(&f, &v),
        vec![(format!("{} \u{b7} nowhere else", seed.name), true)]
    );
}

/// Invariant: While the seals wait for the session's randomness, the card lists the wait as lost in the error colour, and it goes once the answers they take have arrived.
/// Regression: A lock of a vault with changes waited for randomness and the card said nothing, as the Power sheet does.
/// Owner: app
#[test]
fn the_card_lists_the_seals_waiting_for_randomness_until_it_arrives() {
    let f = made("Work key", 2, 0);
    let waiting = TestView::device().with_vault_seal(Vec::new(), 3);
    assert_eq!(
        wiped_of(&f, &waiting),
        vec![("Waiting for randomness".to_owned(), true)]
    );
    let ready = TestView::device()
        .with_vault_seal(Vec::new(), 3)
        .with_seeded()
        .with_answers(3);
    assert!(wiped_of(&f, &ready).is_empty());
}

/// Invariant: While the seals wait for randomness, the card names each open vault whose changes wait, and names none once the answers have arrived.
/// Regression: The card said only that the seals wait, and the vault whose changes a lock would lose was named nowhere.
/// Owner: app
#[test]
fn the_card_names_each_vault_whose_changes_wait_for_randomness() {
    let f = made("Work key", 2, 0);
    let waiting = TestView::device()
        .with_vault_seal(Vec::new(), 3)
        .with_unsealed_vaults(&["Home"]);
    assert_eq!(
        wiped_of(&f, &waiting),
        vec![
            ("Waiting for randomness".to_owned(), true),
            ("Home \u{b7} Changes not sealed".to_owned(), true),
        ]
    );
    let ready = TestView::device()
        .with_vault_seal(Vec::new(), 3)
        .with_unsealed_vaults(&["Home"])
        .with_seeded()
        .with_answers(3);
    assert!(wiped_of(&f, &ready).is_empty());
}

/// Invariant: A vault the seals cannot write that shows a label is named once on the card, by its label, where the seals also wait for randomness.
/// Regression: The block named the vault by its file and the unsealed line by its label, so a labelled vault stood on the card twice.
/// Owner: app
#[test]
fn a_labelled_vault_the_lock_would_lose_is_named_once_on_the_card() {
    let f = made("Work key", 2, 0);
    let view = TestView::device()
        .with_vault_seal(
            vec![LockBlock {
                name: Text::of("Home"),
                over: Some(12),
                short: None,
                moved: None,
            }],
            3,
        )
        .with_unsealed_vaults(&["Home"]);
    let named = wiped_of(&f, &view)
        .into_iter()
        .filter(|(l, _)| l.starts_with("Home "))
        .count();
    assert_eq!(named, 1);
}
