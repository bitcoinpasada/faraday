//! The backup an open vault keeps of a wallet, as the Backups page is given it: which seeds each
//! place keeps and what its files are called, by what a person checking a place would look for.

use faraday_app_test::TestView;
use faraday_plan::{At, Note, Tag, What};
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::tests::{begun_run, held, on, tell};
use crate::tests_plan::shelf_with;
use crate::{Own, kept_backup};

/// A plan split over three places: the first seed's words at the first with a share, a share at
/// each of the others, and the public files on the stick of files.
const PLAN: &str = "seeds 1000\nplaces 3\nsplit 1\nwallet 1000\nsoftware 01100\nform 01\nomit 1\nvault 0 100\nsticks 0 000\nspot place0 w0 share0\nspot place1 share1\nspot place2 share2\nspot files wallet\n";

/// Invariant: The backup read from an open vault gives each place the seed whose words it keeps and its sheet by the name it is made under, the plan's name for a place and its checks' dates; the public files are named for a wallet loaded here and not for one only the vault describes.
/// Regression: The page was given no places, or a place's files under names nothing is made as, so a stick that holds them read as not made.
/// Owner: app
#[test]
fn a_kept_plan_gives_each_place_its_seeds_and_files() {
    let view = TestView::device().with_selftest_passed();
    let held = held("Savings", true, 0);
    let mut cx = on(&view, &held);
    let session = cx.view.session;
    let wallet = &session.wallets()[0];
    let text = wallet.policy.to_descriptor_checksummed();
    assert!(kept_backup(&cx, &wallet.policy, "Savings", Some(wallet)).is_none());
    let shelf = shelf_with(vec![
        Record::new(kind::PLAN)
            .with(field::PLAN_WALLET, text.as_bytes())
            .with(field::PLAN_ANSWERS, PLAN.as_bytes())
            .with(field::PLAN_PLACE, b"Bank box")
            .with(field::PLAN_NOTE, b"checked place0 w0 2026-08-24"),
    ]);
    cx.view.vaults = &shelf;
    let read = |loaded| {
        let kept = kept_backup(&cx, &wallet.policy, "Savings", loaded);
        kept.expect("the vault keeps its plan")
    };
    let kept = read(Some(wallet));
    let at = |at: At| kept.spots.iter().find(|s| s.at == at).expect("the place");
    let first = wallet.policy.keys()[0].fingerprint().expect("its key's");
    assert_eq!(at(At::Place(0)).copies, [first.0]);
    assert_eq!(at(At::Place(0)).tag, Tag::Secret);
    assert_eq!(at(At::Place(0)).files, ["savings-share-1-of-3.pdf"]);
    assert!(at(At::Place(1)).copies.is_empty());
    assert_eq!(kept.names[0], "Bank box");
    assert!(
        matches!(&kept.notes[..], [Note::Checked(At::Place(0), What::Written(_), d)] if d == "2026-08-24"),
        "{:?}",
        kept.notes
    );
    assert!(!at(At::Files).files.is_empty());
    let unloaded = read(None);
    assert!(
        unloaded
            .spots
            .iter()
            .all(|s| s.at != At::Files || s.files.is_empty())
    );
}

/// A plan over three vaults and two places: the second seed's words on paper beside a share's file;
/// the first seed in the first vault, the second, whose passphrase is on paper at the other place,
/// in the second, and that passphrase alone in the third.
const SEALED: &str = "seeds 1010\nplaces 2\nsplit 1\nwallet 0100\nsoftware 00000\nform 01\nomit 1\npass 1 010\nvault 0 100\nvault 1 010\nvault 2 000\nsticks 0 10\nsticks 1 10\nsticks 2 10\nspot place0 w1 share0 stick0 stick1 stick2\nspot place1 p1 share1 share2\nspot vault0 seed0 wallet\nspot vault1 seed1 wallet\nspot vault2 vpass1 wallet\n";

/// Invariant: Read for a wallet whose keys are not loaded, a kept plan still gives each place the seeds whose copies it keeps and each vault the seeds sealed in it; a vault that is to hold a passphrase alone, or a seed whose passphrase is kept elsewhere, is said to hold what no seed's id tells.
/// Regression: A seed not loaded was left out of its place, so a share's file there, or a vault that held the wallet and not the seed, stood for the seed's copy.
/// Owner: app
#[test]
fn a_kept_plan_names_the_seeds_that_are_not_loaded() {
    let held = held("Savings", false, 0);
    let policy = &held.wallets_ref()[0].policy;
    let shelf = shelf_with(vec![
        Record::new(kind::PLAN)
            .with(
                field::PLAN_WALLET,
                policy.to_descriptor_checksummed().as_bytes(),
            )
            .with(field::PLAN_ANSWERS, SEALED.as_bytes()),
    ]);
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf));
    let cx = on(&view, &held);
    let kept = kept_backup(&cx, policy, "Savings", None).expect("the vault keeps its plan");
    let seed = |i: usize| policy.keys()[i].fingerprint().expect("its key's").0;
    let at = |at: At| {
        let spot = kept.spots.iter().find(|s| s.at == at).expect("the place");
        (spot.copies.clone(), spot.untold)
    };
    assert_eq!(at(At::Place(0)), (vec![seed(1)], false));
    assert_eq!(at(At::Vault(0)), (vec![seed(0)], false));
    assert_eq!(at(At::Vault(1)), (vec![seed(1)], true));
    assert_eq!(at(At::Vault(2)), (Vec::new(), true));
}

/// Invariant: A place named in a backup under way is called that for its wallet before the vault keeps the name, the other places as the vault names them; no other wallet is given those names.
/// Regression: Backups called a place by the vault's older name, or by its number, while its backup under way showed the name just typed.
/// Owner: app
#[test]
fn a_backup_under_way_names_its_places_before_the_vault() {
    let held = held("Savings", true, 0);
    let text = held.wallets_ref()[0].policy.to_descriptor_checksummed();
    let kept = shelf_with(vec![
        Record::new(kind::PLAN)
            .with(field::PLAN_WALLET, text.as_bytes())
            .with(field::PLAN_ANSWERS, PLAN.as_bytes())
            .with(field::PLAN_PLACE, b"Bank box")
            .with(field::PLAN_PLACE, b"Home safe"),
    ]);
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(kept));
    let cx = on(&view, &held);
    let mut state = begun_run(&cx);
    let _ = tell(&mut state, &cx, Own::Rename(0));
    let typed = faraday_text::secret::SecretText::of("Notary");
    let fill = faraday_text_field::Msg::Fill(typed);
    let _ = tell(&mut state, &cx, Own::NameField(fill));
    let _ = tell(&mut state, &cx, Own::Rename(1));
    let names = state.inner().place_names(held.wallets_ref()[0].id);
    assert_eq!(names.expect("its backup")[..2], ["Notary", "Home safe"]);
    let other = faraday_kernel::WalletId::minted(9);
    assert!(state.inner().place_names(other).is_none());
}

/// Invariant: A codex32 share kept as a file on a stick is among that stick's secret files on Backups, by the name it is written under, and is no public file of the place.
/// Regression: A codex32 string's file let out for a stick was not counted as a secret let out. 5b36f5ce5
/// Owner: app
#[test]
fn a_codex32_file_on_a_stick_is_a_secret_file_of_its_place() {
    use faraday_plan::{Answers, KeyForm, Medium, Piece, Spot, Writing, Written};
    let held = crate::tests_codex32::held();
    let policy = &held.wallets_ref()[0].policy;
    let share = What::Written(Written {
        form: KeyForm::Codex32,
        seed: 0,
        piece: Piece::Part(crate::tests_codex32::A),
        writing: Writing::Codex32String,
        medium: Medium::File,
    });
    let begun = begun_run(&on(&TestView::device(), &held));
    let mut answers: Answers = begun.inner().answers().clone();
    let stick = At::Stick(0, 0);
    let c = faraday_app_test::test_compute();
    let mut map = faraday_plan::place_map(c, begun.inner().shape(), &answers);
    map.retain(|s| s.at != stick);
    map.push(Spot {
        at: stick,
        holds: vec![(share, Tag::Secret)],
    });
    answers.map = Some(map);
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(crate::tests_plan::shelf(policy, &answers)));
    let cx = on(&view, &held);
    let kept = kept_backup(&cx, policy, "Vector", None).expect("the vault keeps its plan");
    // A place's row has what its sticks hold.
    let at = kept.spots.iter().find(|s| s.at == At::Place(0));
    let at = at.expect("the stick's place");
    let fp = policy.keys()[0].fingerprint().expect("its key's");
    let name = format!("codex32-{fp}-a.txt").to_lowercase();
    assert_eq!(at.secret, [name.as_str()]);
    assert!(at.files.iter().all(|f| *f != name.as_str()));
}
