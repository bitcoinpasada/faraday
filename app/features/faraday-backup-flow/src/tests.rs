//! Backing up a key: the plan, the Where card's edits and the names of a seed's files. The step
//! flow, the sticks and the kept state are tested with their own files.

use faraday_plan::{At, Spot, Tag, What};
use faraday_text::Text;

use crate::edit::{self, Declined, PlaceSlots, Rules, remove_place};
use crate::kind::Kind;
use crate::plan::{Plan, Target, VaultPlan, stick_target, target_stick};
use crate::seed_names::seed_stick_file_of;
use faraday_present::wallet_files::seed_stick_name;

mod another_vault;
mod boot_part_stick;
mod checked_stick_sheet;
mod copy_key;
mod fewest_sticks;
mod files_on_sticks;
mod first_vault_by_itself;
mod gpg_key_made;
mod gpg_restore;
mod has_the_first_copy;
mod layout_counts;
mod lock_and_write_again;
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
mod one_vault_twice;
mod other_bytes;
mod picture_read_back;
mod plain_file_once_more;
mod plan_after_lock;
mod public_files_not_with_a_secret;
mod public_files_own_stick;
mod pulled_while_writing;
mod read_back_fails;
mod read_only_stick;
mod release_after_every_stick;
mod resume_the_keys_flow;
mod round_copy;
mod row_name;
mod sealed_vaults;
mod second_copy_is_held;
mod stick_fixture;
mod take_off_keeps_the_key;
mod two_sticks_in;
mod use_the_boot_stick;
mod vault_on_no_stick;
mod wallet_heading;
mod which_stick_is_in;
mod write_a_stick;
mod writing_line;
mod written_stick_keeps_its_vaults;
mod written_time_is_checked;

fn plan(places: &[&[usize]], vaults: usize) -> Plan {
    Plan {
        places: places.iter().map(|p| p.to_vec()).collect(),
        vaults: vec![VaultPlan::default(); vaults],
        ..Plan::default()
    }
}

/// Every place's stick is written.
fn written(n: usize) -> Vec<PlaceSlots> {
    vec![
        PlaceSlots {
            has_slots: true,
            written: true,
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

/// Invariant: I destroyed this copy takes its place out, moves the later places up, follows the public files and a vault's source, and drops a vault that no place keeps.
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
    let places = written(3);
    let r = rules(Kind::Gpg, &[], false, &places);
    let edit = remove_place(&mut p, &r, 1).expect("a written place goes");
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
    let edit = remove_place(&mut q, &r, 1).expect("a written place goes");
    assert_eq!(q.public_at, 0);
    assert_eq!(edit.dropped, vec![1]);
    let tidied = edit::settle(&mut q, Kind::Gpg).expect("a key's vaults are tidied");
    assert_eq!(tidied.dropped, vec![1]);
    assert_eq!(q.vaults.len(), 1);
}

/// Invariant: A flow never goes below its fewest places by I destroyed this copy, and never takes the made key out of every vault it was made in.
/// Regression: It takes a GPG key down to one place, or removes the only place whose vault holds the made key.
/// Owner: app
#[test]
fn a_removal_keeps_the_minimum_and_the_made_key() {
    let places = written(3);
    let mut two = plan(&[&[0], &[0]], 1);
    let two_written = written(2);
    let r = rules(Kind::Gpg, &[], false, &two_written);
    assert_eq!(remove_place(&mut two, &r, 0), Err(Declined::AtMinimum));
    assert_eq!(two.places.len(), 2);
    // A wallet may go down to one place, and no further.
    let mut w = plan(&[&[0], &[0]], 1);
    let wr = rules(Kind::Wallet, &[], false, &two_written);
    assert!(remove_place(&mut w, &wr, 1).is_ok());
    assert_eq!(remove_place(&mut w, &wr, 0), Err(Declined::AtMinimum));
    // Vault 1 is the only one the key was made in, and place 2 is its only place.
    let mut p = plan(&[&[0], &[0], &[1]], 2);
    let made = rules(Kind::Gpg, &[1], true, &places);
    assert_eq!(remove_place(&mut p, &made, 2), Err(Declined::KeyLost));
    assert_eq!(p.places.len(), 3);
    assert!(remove_place(&mut p, &made, 0).is_ok());
}

/// Invariant: I destroyed this copy for a place the plan does not have, or that has no stick, is refused and changes nothing.
/// Regression: A replayed or stale press with a place past the end panics on an index.
/// Owner: app
#[test]
fn a_place_past_the_end_is_refused() {
    let places = written(3);
    let r = rules(Kind::Gpg, &[], false, &places);
    let mut p = plan(&[&[0], &[0], &[0]], 1);
    let before = p.clone();
    assert_eq!(remove_place(&mut p, &r, 9), Err(Declined::NoSuch));
    assert_eq!(p, before);
    // The slots of a place past the end are none: nothing to remove there.
    let mut short = plan(&[&[0], &[0], &[0]], 1);
    let none = rules(Kind::Gpg, &[], false, &[]);
    assert_eq!(remove_place(&mut short, &none, 1), Err(Declined::NoSuch));
    // Slots the flow still holds for a place the plan no longer has remove nothing.
    let stale = written(6);
    let rs = rules(Kind::Gpg, &[], false, &stale);
    assert_eq!(remove_place(&mut short, &rs, 4), Err(Declined::NoSuch));
    assert_eq!(short.places.len(), 3);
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
