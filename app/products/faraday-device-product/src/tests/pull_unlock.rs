//! The last stick pulled with Files shown unlocks the vault sealed for the visit, run whole by the
//! stick put in and pulled and the presses the Unlock card draws (`docs/FLOWS.md`, "Pulling the
//! stick"; `main`'s `visit_pulled`).

use faraday_fixture_adapters::Fixtures;
use faraday_port::bytes::Bytes;
use faraday_port::storage::Carry;
use faraday_text::Text;

use super::stick_visit_routes::{kit, open_files, plug};
use super::{Press, Run, has};

/// The Unlock card's own press.
fn unlock() -> Press {
    Press::Vaults(faraday_vaults::Press::Unlock(
        faraday_vault_unlock::Press::Unlock,
    ))
}

/// The product with a stick in and the test vault in the Outbox (`outbox`) or the Inbox, as a lock
/// leaves them, on Files.
fn with_the_vault(tag: &str, outbox: bool) -> (Run, super::Kit) {
    let kit = kit(tag, &[("note.txt", b"note".to_vec())]);
    let vault = || {
        vec![(
            Text::of("test.kdbx"),
            Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
        )]
    };
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(Carry {
        inbox: if outbox { Vec::new() } else { vault() },
        outbox: if outbox { vault() } else { Vec::new() },
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 480, 640);
    run.watch_text();
    open_files(&mut run);
    (run, kit)
}

/// Invariant: Pulling the last stick with Files shown unlocks the vault waiting in the Outbox for the stick: its Unlock card comes up, and the passphrase opens the vault; no such card stands while the stick is in.
/// Regression: The pull left the person on Files with a sealed vault and nothing to open it, and the app had no route from the pull to the vault owner's Unlock of a file (main's visit_unlocks).
/// Owner: app
#[test]
fn pulling_the_stick_unlocks_the_vault_made_for_it() {
    let (mut run, _kit) = with_the_vault("pull-unlock-outbox", true);
    assert!(!has(&run, &unlock()), "no Unlock while the stick is in");
    plug(&mut run, false);
    assert!(
        has(&run, &unlock()),
        "the Unlock card is up: {:?}",
        run.texts()
    );
    run.typed("test vault");
    run.touch(&unlock());
    let opened = faraday_vaults::ANCHORS[2];
    assert_eq!(run.page(), (opened.scope, opened.n), "the vault is open");
}

/// Invariant: A vault file that came from a stick (in the Inbox) and was not written by the last write is not unlocked by the pull; nor is a pull with no vault at all.
/// Regression: Every pull put the Unlock card up over whatever vault file Files held, including one the person had only read in.
/// Owner: app
#[test]
fn pulling_the_stick_leaves_a_vault_read_in_alone() {
    let (mut run, _kit) = with_the_vault("pull-unlock-inbox", false);
    plug(&mut run, false);
    assert!(!has(&run, &unlock()), "no Unlock card: {:?}", run.texts());
    let kit = kit("pull-unlock-none", &[("note.txt", b"note".to_vec())]);
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(480, 640, 286);
    let mut none = Run::start_with(fixtures, 480, 640);
    open_files(&mut none);
    plug(&mut none, false);
    assert!(!has(&none, &unlock()), "no Unlock card with no vault");
}
