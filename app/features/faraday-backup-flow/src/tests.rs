//! Backing up a key: the plan, the Where card's edits and the names of a seed's files. The step
//! flow, the sticks and the kept state are tested with their own files.

use faraday_plan::{At, Spot, Tag, What};
use faraday_text::Text;

use crate::BackupFlow;
use crate::edit::{
    self, Declined, Gated, PlaceSlots, Rules, add_place, also_vault, can_continue,
    ignored_while_writing, place_vault, remove_place, together,
};
use crate::kind::Kind;
use crate::plan::{Plan, Target, VaultPlan, stick_target, target_stick};
use crate::seed_names::{seed_stick_file_of, seed_stick_name};

mod another_vault;
mod boot_part_stick;
mod checked_stick_sheet;
mod gpg_restore;
mod has_the_first_copy;
mod layout_counts;
mod make_put;
mod make_refused;
mod marks_back;
mod name_taken_back;
mod name_taken_overwrite;
mod name_taken_save_beside;
mod no_room_stick;
mod not_fat_stick;
mod not_the_stick_read;
mod numbered_copy_reads_as_bound;
mod plan_after_lock;
mod public_files_not_with_a_secret;
mod public_files_own_stick;
mod pulled_while_writing;
mod read_back_fails;
mod read_only_stick;
mod release_after_every_stick;
mod resume_the_keys_flow;
mod sealed_vaults;
mod second_copy_is_held;
mod stick_fixture;
mod take_off_keeps_the_key;
mod two_sticks_in;
mod use_the_boot_stick;
mod vault_on_no_stick;
mod wallet_round;
mod write_a_stick;
mod written_stick_keeps_its_vaults;
mod written_time_is_checked;

fn plan(places: &[&[usize]], vaults: usize) -> Plan {
    Plan {
        places: places.iter().map(|p| p.to_vec()).collect(),
        vaults: vec![VaultPlan::default(); vaults],
        ..Plan::default()
    }
}

/// Every place has a stick asked for and none is written.
fn open(n: usize) -> Vec<PlaceSlots> {
    vec![
        PlaceSlots {
            has_slots: true,
            written: false,
        };
        n
    ]
}

fn rules<'a>(kind: Kind, made_in: &'a [usize], made: bool, places: &'a [PlaceSlots]) -> Rules<'a> {
    Rules {
        kind,
        made,
        made_in,
        places,
    }
}

/// Invariant: A kept target code reads back as the stick it names, and a code that names no stick (a further stick numbered 0, a missing part, trailing parts, a word) is none.
/// Regression: A kept state with `a1.-.0` is read as another stick that no plan names, or a malformed code is read as place 0.
/// Owner: app
#[test]
fn a_target_code_reads_back_and_a_bad_one_is_none() {
    for t in [
        Target::Place(3),
        Target::PlaceVault(2, 1),
        Target::Files,
        Target::PlaceFiles(4),
        Target::Another(1, Some(2), 1),
        Target::Another(5, None, 2),
        Target::Public,
    ] {
        assert_eq!(Target::from_code(&t.code()), Some(t));
    }
    for bad in [
        "a1.-.0", "a1.2.0", "a1.2", "a1.2.1.3", "a.-.1", "q1", "q1.x", "p", "px", "x", "", "r-1",
    ] {
        assert_eq!(Target::from_code(bad), None, "{bad}");
    }
}

/// Invariant: A stick of files and the stick of public files are never a vault's stick; the other targets say their place.
/// Regression: The public stick is read as a vault stick and a vault is asked of it.
/// Owner: app
#[test]
fn only_a_place_stick_carries_a_vault() {
    assert!(!Target::Files.vault_stick());
    assert!(!Target::Public.vault_stick());
    assert!(!Target::PlaceFiles(1).vault_stick());
    assert!(!Target::Another(1, None, 1).vault_stick());
    assert_eq!(Target::Another(1, Some(0), 1).place(), Some(1));
    assert_eq!(Target::Another(1, None, 1).files_place(), Some(1));
    assert_eq!(Target::PlaceVault(2, 0).place(), Some(2));
}

/// Invariant: A GPG key and Secure Boot keys need two places with a stick before Continue, a wallet needs none.
/// Regression: A GPG key goes on with one place, so its only copy is on one stick.
/// Owner: app
#[test]
fn a_key_that_cannot_be_made_again_needs_two_places() {
    let one = plan(&[&[0]], 1);
    let two = plan(&[&[0], &[0]], 1);
    let none = plan(&[&[], &[]], 1);
    for kind in [Kind::Gpg, Kind::SecureBoot] {
        assert!(!can_continue(&one, kind));
        assert!(!can_continue(&none, kind));
        assert!(can_continue(&two, kind));
    }
    assert!(can_continue(&none, Kind::Wallet));
}

/// Invariant: Taking a place out before its write drops its stick, moves the later places up, follows the public files and a vault's source, and drops a vault that no place keeps.
/// Regression: A place number after the removed place is left as it was, so a later place's stick, the public files or an existing vault's source point at the wrong place.
/// Owner: app
#[test]
fn removing_a_place_moves_the_later_ones_up() {
    let mut p = plan(&[&[0], &[1], &[0]], 2);
    p.public_at = 2;
    p.together = vec![2];
    p.place_files = vec![1, 2];
    p.joined = vec![(2, 0, 1)];
    p.vaults[1].from = Some((2, Text::of("a.kdbx")));
    let places = open(3);
    let r = rules(Kind::Gpg, &[], false, &places);
    let edit = remove_place(&mut p, &r, 1, false).expect("an unwritten place goes");
    assert_eq!(p.places, vec![vec![0], vec![0]]);
    assert_eq!(p.public_at, 1);
    assert_eq!(p.together, vec![1]);
    assert_eq!(p.place_files, vec![1]);
    assert_eq!(p.joined, vec![(1, 0, 1)]);
    assert_eq!(p.vaults[1].from, Some((1, Text::of("a.kdbx"))));
    // Vault 1 is still kept by the joined stick, so none is dropped.
    assert!(edit.dropped.is_empty());
    // The place the public files were at goes: they fall back to the first place.
    let mut q = plan(&[&[0], &[1], &[0]], 2);
    q.public_at = 1;
    let edit = remove_place(&mut q, &r, 1, false).expect("an unwritten place goes");
    assert_eq!(q.public_at, 0);
    assert_eq!(edit.dropped, vec![1]);
    let tidied = edit::settle(&mut q, Kind::Gpg).expect("a key's vaults are tidied");
    assert_eq!(tidied.dropped, vec![1]);
    assert_eq!(q.vaults.len(), 1);
}

/// Invariant: A place with a written stick leaves only as destroyed and a place not written only before its write.
/// Regression: Destroyed on a place not written yet, or Remove on a written one, takes the place out.
/// Owner: app
#[test]
fn a_written_place_leaves_only_as_destroyed() {
    let mut places = open(3);
    places[2].written = true;
    let r = rules(Kind::Gpg, &[], false, &places);
    let mut p = plan(&[&[0], &[0], &[0]], 1);
    assert_eq!(
        remove_place(&mut p, &r, 2, false),
        Err(Declined::WrongState)
    );
    assert_eq!(remove_place(&mut p, &r, 0, true), Err(Declined::WrongState));
    assert_eq!(p.places.len(), 3);
    assert!(remove_place(&mut p, &r, 2, true).is_ok());
    assert_eq!(p.places.len(), 2);
}

/// Invariant: A flow never goes below its fewest places by removing one, and never takes the made key out of every vault it was made in.
/// Regression: Remove takes a GPG key down to one place, or removes the only place whose vault holds the made key.
/// Owner: app
#[test]
fn a_removal_keeps_the_minimum_and_the_made_key() {
    let places = open(3);
    let mut two = plan(&[&[0], &[0]], 1);
    let two_open = open(2);
    let r = rules(Kind::Gpg, &[], false, &two_open);
    assert_eq!(
        remove_place(&mut two, &r, 0, false),
        Err(Declined::AtMinimum)
    );
    assert_eq!(two.places.len(), 2);
    // A wallet may go down to one place, only as destroyed.
    let mut w = plan(&[&[0], &[0]], 1);
    let wr = rules(Kind::Wallet, &[], false, &two_open);
    assert_eq!(remove_place(&mut w, &wr, 0, false), Err(Declined::Wallet));
    assert!(remove_place(&mut w, &wr, 0, true).is_err());
    // Vault 1 is the only one the key was made in, and place 2 is its only place.
    let mut p = plan(&[&[0], &[0], &[1]], 2);
    let made = rules(Kind::Gpg, &[1], true, &places);
    assert_eq!(
        remove_place(&mut p, &made, 2, false),
        Err(Declined::KeyLost)
    );
    assert_eq!(p.places.len(), 3);
    assert!(remove_place(&mut p, &made, 0, false).is_ok());
}

/// Invariant: A place or vault number the plan does not have is refused and changes nothing, in every edit of the Where card.
/// Regression: A replayed or stale press with a place past the end panics on an index.
/// Owner: app
#[test]
fn a_place_or_vault_past_the_end_is_refused() {
    let places = open(3);
    let r = rules(Kind::Gpg, &[], false, &places);
    let mut p = plan(&[&[0], &[0], &[0]], 1);
    let before = p.clone();
    assert_eq!(remove_place(&mut p, &r, 9, false), Err(Declined::NoSuch));
    assert_eq!(remove_place(&mut p, &r, 3, true), Err(Declined::NoSuch));
    assert_eq!(place_vault(&mut p, &r, 9, 0), Err(Declined::NoSuch));
    assert_eq!(also_vault(&mut p, &r, 9, 0), Err(Declined::NoSuch));
    assert_eq!(also_vault(&mut p, &r, 0, 5), Err(Declined::NoSuch));
    assert_eq!(together(&mut p, &r, 9), Err(Declined::NeedsTwo));
    assert!(!p.toggle_place_vault(9, 0));
    assert!(!p.remove_place(9));
    assert_eq!(p, before);
    // The slots of a place past the end are none: nothing to remove there.
    let mut short = plan(&[&[0], &[0], &[0]], 1);
    let none = rules(Kind::Gpg, &[], false, &[]);
    assert_eq!(
        remove_place(&mut short, &none, 1, false),
        Err(Declined::NoSuch)
    );
    // Slots the flow still holds for a place the plan no longer has remove nothing.
    let stale = open(6);
    let rs = rules(Kind::Gpg, &[], false, &stale);
    assert_eq!(
        remove_place(&mut short, &rs, 4, false),
        Err(Declined::NoSuch)
    );
    assert_eq!(short.places.len(), 3);
}

/// Invariant: A place that names a vault the plan does not have keeps no vault in use, and tidying sends it to the first vault as it always was.
/// Regression: A place naming vault 7 of 1 panics `used_vaults` or `tidy` on an index.
/// Owner: app
#[test]
fn a_place_naming_a_missing_vault_does_not_panic() {
    let mut p = plan(&[&[0], &[7], &[1]], 2);
    assert_eq!(p.used_vaults(), vec![0, 1]);
    let tidied = p.tidy();
    assert!(tidied.dropped.is_empty());
    let mut q = plan(&[&[1], &[7]], 3);
    q.joined = vec![(0, 0, 9)];
    let tidied = q.tidy();
    assert_eq!(tidied.dropped, vec![0, 2]);
    assert_eq!(q.vaults.len(), 1);
    assert_eq!(q.places, vec![vec![0], vec![0]]);
    assert_eq!(q.joined, vec![(0, 0, 0)]);
}

/// Invariant: A place keeps vault `v`'s stick alone, a vault number past the last makes a new vault, a place with a written stick or a made key's only home is not changed, and the vaults no place keeps are told.
/// Regression: Choosing another vault for a place takes the made key out of its only vault, changes a written place, or leaves the old vault in the plan.
/// Owner: app
#[test]
fn a_place_takes_another_vault_unless_written_or_the_key_would_be_lost() {
    let places = open(2);
    let r = rules(Kind::Gpg, &[], false, &places);
    let mut p = plan(&[&[0], &[0]], 1);
    p.together = vec![0];
    p.joined = vec![(0, 0, 1)];
    let edit = place_vault(&mut p, &r, 0, 5).expect("a new vault");
    assert_eq!(p.vaults.len(), 2);
    assert_eq!(p.places[0], vec![1]);
    assert!(p.together.is_empty());
    assert!(p.joined.is_empty());
    assert!(edit.dropped.is_empty());
    let mut written = open(2);
    written[1].written = true;
    let rw = rules(Kind::Gpg, &[], false, &written);
    assert_eq!(place_vault(&mut p, &rw, 1, 1), Err(Declined::Written));
    assert_eq!(also_vault(&mut p, &rw, 1, 1), Err(Declined::Written));
    assert_eq!(p.places[1], vec![0]);
    // The key was made in vault 0, which place 1 keeps alone: moving it away loses the key.
    let made = rules(Kind::Gpg, &[0], true, &places);
    assert_eq!(place_vault(&mut p, &made, 1, 1), Err(Declined::KeyLost));
    assert_eq!(p.places[1], vec![0]);
    assert_eq!(
        place_vault(&mut p, &rules(Kind::Wallet, &[], false, &places), 0, 0),
        Err(Declined::Wallet)
    );
}

/// Invariant: A place may keep several vaults' sticks but never drops its last, and the vaults joined to a stick that stays go with it.
/// Regression: Also keep on the only vault of a place drops the place's stick, or a joined vault follows the wrong stick after a change.
/// Owner: app
#[test]
fn a_place_keeps_a_stick_and_joined_vaults_follow_theirs() {
    let places = open(2);
    let r = rules(Kind::Gpg, &[], false, &places);
    let mut p = plan(&[&[0], &[0]], 3);
    assert_eq!(also_vault(&mut p, &r, 0, 0), Err(Declined::LastVault));
    assert!(also_vault(&mut p, &r, 0, 1).is_ok());
    assert_eq!(p.places[0], vec![0, 1]);
    p.joined = vec![(0, 1, 2), (1, 0, 2)];
    assert!(also_vault(&mut p, &r, 0, 0).is_ok());
    assert_eq!(p.places[0], vec![1]);
    // Vault 2 was joined to the stick of vault 1, now the place's first stick.
    assert!(p.joined.contains(&(0, 0, 2)));
    assert!(p.joined.contains(&(1, 0, 2)));
    // The key made in vault 0 is still kept by place 1.
    let made = rules(Kind::Gpg, &[0], true, &places);
    let mut q = plan(&[&[0, 1], &[1]], 2);
    assert_eq!(also_vault(&mut q, &made, 0, 0), Err(Declined::KeyLost));
}

/// Invariant: One stick for both needs a place with two vaults and no written stick, and a second press undoes it.
/// Regression: One stick for both is set on a place with one vault, or changes a place already written.
/// Owner: app
#[test]
fn one_stick_for_both_needs_two_vaults_and_no_write() {
    let mut places = open(2);
    let mut p = plan(&[&[0, 1], &[0]], 2);
    let r = rules(Kind::Gpg, &[], false, &places);
    assert_eq!(together(&mut p, &r, 1), Err(Declined::NeedsTwo));
    assert!(together(&mut p, &r, 0).is_ok());
    assert!(p.one_stick(0));
    assert_eq!(p.place_targets(), vec![Target::Place(0), Target::Place(1)]);
    assert!(together(&mut p, &r, 0).is_ok());
    assert_eq!(
        p.place_targets(),
        vec![
            Target::PlaceVault(0, 0),
            Target::PlaceVault(0, 1),
            Target::Place(1)
        ]
    );
    places[0].written = true;
    let rw = rules(Kind::Gpg, &[], false, &places);
    assert_eq!(together(&mut p, &rw, 0), Err(Declined::Written));
}

/// Invariant: Adding a place keeps the first vault in use, makes a vault if the plan had none, and is not done for a wallet.
/// Regression: Add a place on a plan with no vault leaves a place naming a vault that does not exist.
/// Owner: app
#[test]
fn adding_a_place_names_a_vault_that_exists() {
    let mut p = plan(&[&[1]], 2);
    add_place(&mut p, Kind::SecureBoot).expect("a key's place is added");
    assert_eq!(p.places, vec![vec![1], vec![1]]);
    let mut empty = Plan::default();
    add_place(&mut empty, Kind::Gpg).expect("a key's place is added");
    assert_eq!(empty.vaults.len(), 1);
    assert_eq!(empty.places, vec![vec![0]]);
    assert_eq!(add_place(&mut empty, Kind::Wallet), Err(Declined::Wallet));
    assert_eq!(empty.places.len(), 1);
}

/// Invariant: A press that changes the plan, and Back and Leave, are ignored while a write is under way and no other press is.
/// Regression: Back during a write leaves the flow with a stick half written, or the plan changes under the write.
/// Owner: app
#[test]
fn a_write_under_way_blocks_the_plan_and_the_way_out() {
    for g in [Gated::PlanPress, Gated::Out] {
        assert!(ignored_while_writing(true, g));
        assert!(!ignored_while_writing(false, g));
    }
    assert!(!ignored_while_writing(true, Gated::Other));
}

/// Invariant: The default key plan is one new vault at two places, and its sticks are the two places'.
/// Regression: The default GPG plan starts with one place, which Continue then refuses.
/// Owner: app
#[test]
fn the_default_key_plan_is_two_places_one_vault() {
    let p = Plan::key_default();
    assert_eq!(p.place_targets(), vec![Target::Place(0), Target::Place(1)]);
    assert_eq!(p.used_vaults(), vec![0]);
    assert_eq!(p.places_of(0), vec![0, 1]);
    assert!(can_continue(&p, Kind::Gpg));
}

/// Invariant: A wallet's map reads as the flow's sticks: a place's only vault stick is the place, later sticks of a vault or of files are numbered, and a stick index past the place's sticks is none.
/// Regression: A stick index past a place's sticks names a stick, or a second stick of files is named like the first.
/// Owner: app
#[test]
fn a_map_reads_as_sticks_and_back() {
    let sticks = vec![
        Spot {
            at: At::Stick(0, 0),
            holds: vec![(What::VaultStick(0), Tag::Public)],
        },
        Spot {
            at: At::Stick(0, 1),
            holds: vec![(What::VaultStick(0), Tag::Public)],
        },
        Spot {
            at: At::Stick(0, 2),
            holds: vec![(What::Sheet, Tag::Public)],
        },
        Spot {
            at: At::Stick(0, 3),
            holds: vec![(What::Sheet, Tag::Public)],
        },
        Spot {
            at: At::Stick(1, 0),
            holds: vec![(What::VaultStick(1), Tag::Public)],
        },
    ];
    assert_eq!(stick_target(&sticks, 0, 0), Some(Target::PlaceVault(0, 0)));
    assert_eq!(
        stick_target(&sticks, 0, 1),
        Some(Target::Another(0, Some(0), 1))
    );
    assert_eq!(stick_target(&sticks, 0, 2), Some(Target::PlaceFiles(0)));
    assert_eq!(
        stick_target(&sticks, 0, 3),
        Some(Target::Another(0, None, 1))
    );
    assert_eq!(stick_target(&sticks, 1, 0), Some(Target::Place(1)));
    assert_eq!(stick_target(&sticks, 1, 1), None);
    assert_eq!(stick_target(&sticks, 2, 0), None);
    assert_eq!(
        target_stick(&sticks, Target::Another(0, None, 1)),
        Some(At::Stick(0, 3))
    );
    assert_eq!(target_stick(&sticks, Target::Files), None);
    assert_eq!(target_stick(&sticks, Target::Place(7)), None);
}

/// Invariant: A seed's words, SeedQR and passphrase are written as `seed-`, `seedqr-` and `passphrase-` with the fingerprint in lower case, and no other part of a seed is a stick file.
/// Regression: A seed file is named by the upper case fingerprint, or a file of another form is taken for a seed file of a stick.
/// Owner: app
#[test]
fn a_seeds_files_are_named_by_the_lower_case_fingerprint() {
    let name = |w: What| seed_stick_name(w, "ABCD1234").map(|t| t.to_string());
    assert_eq!(
        name(What::seed_file(0)).as_deref(),
        Some("seed-abcd1234.txt")
    );
    assert_eq!(
        name(What::seed_qr_file(2)).as_deref(),
        Some("seedqr-abcd1234.png")
    );
    assert_eq!(
        name(What::PassphraseFile(1)).as_deref(),
        Some("passphrase-abcd1234.txt")
    );
    assert_eq!(name(What::Sheet), None);
    let fps = ["ABCD1234", "00ff00ff"];
    assert!(seed_stick_file_of(&fps, "seed-00ff00ff.txt"));
    assert!(seed_stick_file_of(&fps, "passphrase-abcd1234.txt"));
    assert!(!seed_stick_file_of(&fps, "seed-ffffffff.txt"));
    assert!(!seed_stick_file_of(&[] as &[&str], "seed-abcd1234.txt"));
}

/// Invariant: A kind's kept code reads back, an unknown code is none, and a vault category lists only the keys the flow makes.
/// Regression: A kept state of an unknown kind is read as a GPG key, or Keys is taken as a category the flow makes.
/// Owner: app
#[test]
fn a_kind_reads_back_from_its_code_and_category() {
    for k in [Kind::Gpg, Kind::SecureBoot, Kind::Wallet] {
        assert_eq!(Kind::from_code(k.code()), Some(k));
    }
    assert_eq!(Kind::from_code("nostr"), None);
    assert_eq!(Kind::of_category(Kind::Gpg.category()), Some(Kind::Gpg));
    assert_eq!(
        Kind::of_category(Kind::SecureBoot.category()),
        Some(Kind::SecureBoot)
    );
    assert_eq!(Kind::of_category(Kind::Wallet.category()), None);
}

/// Invariant: A stale press of An existing vault, for a vault the plan lacks or one already found, changes nothing.
/// Regression: A press that arrived after the plan shrank, or after the vault was found, flipped a vault that no longer offered the choice or panicked past the list.
/// Owner: app
#[test]
fn a_stale_press_of_an_existing_vault_changes_nothing() {
    let mut f = BackupFlow::new(Kind::Gpg);
    f.plan.vaults = vec![VaultPlan::default()];
    f.toggle_existing(7);
    assert_eq!(f.plan.vaults.len(), 1);
    assert!(!f.plan.vaults[0].existing);
    f.plan.vaults[0].salt = Some([1; 32]);
    f.toggle_existing(0);
    assert!(!f.plan.vaults[0].existing);
}
