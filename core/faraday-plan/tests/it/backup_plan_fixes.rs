//! Rules of the backup plan that `main`'s fixes restored: the saved plan
//! read back, the one-place warning, the rebuild check, a place's reach and
//! the text file a lock wrote in the picture's place.

use faraday_crypto::work::Compute;
use faraday_plan::{
    AloneKind, Answers, At, Edit, Found, Lost, Mark, Note, Seed, Shape, Spot, Tag, What,
    all_at_one_place, alone, check, form, hand_out, map, notes_after, place_map, reach, tag_of,
    wallet,
};
use faraday_text::Text;

#[expect(clippy::disallowed_methods, reason = "a mint: the plan's tests")]
fn c() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count: |_| {},
        stop: || false,
        progress: |_, _| {},
    })
}

fn seed(name: &str, here: bool, passphrase: bool) -> Seed {
    Seed {
        name: Text::of(name),
        here,
        shares: false,
        passphrase,
        electrum: false,
    }
}

/// A wallet of `seeds` whose `m` sign, its description split into shares
/// when it has more than one seed.
fn wallet_of(m: usize, seeds: Vec<Seed>) -> Shape {
    Shape {
        m,
        paths: Vec::new(),
        keys: seeds.len(),
        splits: seeds.len() > 1,
        seeds,
        vaults: 0,
        seed_alone_fails: false,
        text_files: false,
        silent: false,
        said: false,
    }
}

fn single_key() -> Shape {
    wallet_of(1, vec![seed("a", true, false)])
}

fn text_of(a: &Answers) -> String {
    String::from(&*a.to_text())
}

/// Invariant: A saved plan whose vault or stick row is numbered past what a count can hold is not a plan, and reading it never stops the app.
/// Regression: The rows read are counted with an unchecked addition, so a row numbered at the top of the integer range overflows while the plan is read (main a03053bd2)
/// Owner: domain
#[test]
fn a_plan_row_numbered_past_a_count_is_refused_when_read() {
    let shape = single_key();
    let saved = text_of(&Answers::defaults(&shape));
    let reads = |line: &str| {
        let text = format!("{saved}{line}\n");
        Answers::from_text(&shape, &text).is_some()
    };
    // Row 0 stated again reads: the refusal below is the number's.
    assert!(reads("vault 0 1"));
    assert!(reads("sticks 0 0"));
    for line in [
        format!("vault {} 1", usize::MAX),
        format!("sticks {} 0", usize::MAX),
    ] {
        assert!(!reads(&line), "{line}");
    }
}

/// Invariant: The one-place warning names a place only when it holds every seed of the wallet, those loaded on other devices included.
/// Regression: The warning looks only at the seeds loaded here, so a 2-of-3 with one seed loaded says every secret is at the place that keeps that seed (main c101783ae)
/// Owner: domain
#[test]
fn the_one_place_warning_counts_the_seeds_on_their_own_devices() {
    let c = c();
    let one_here = wallet_of(
        2,
        vec![
            seed("a", true, false),
            seed("b", false, false),
            seed("c", false, false),
        ],
    );
    assert_eq!(
        all_at_one_place(&c, &one_here, &Answers::defaults(&one_here)),
        None
    );
    // The same wallet with all three loaded and their words at one place.
    let all_here = wallet_of(
        2,
        vec![
            seed("a", true, false),
            seed("b", true, false),
            seed("c", true, false),
        ],
    );
    let mut a = Answers::defaults(&all_here);
    a.set_map(vec![Spot {
        at: At::Place(0),
        holds: (0..3).map(|i| (What::words(i), Tag::Secret)).collect(),
    }]);
    assert_eq!(all_at_one_place(&c, &all_here, &a), Some(0));
}

/// Invariant: A plan that keeps only the seed of a key whose seed alone does not give the wallet back does not rebuild it.
/// Regression: The check counts the seed alone as a rebuild whatever the plan records of the wallet, so a backup of the words alone reads as rebuilding a wallet at another account or script (main 90c4949a8)
/// Owner: domain
#[test]
fn a_seed_only_plan_does_not_rebuild_a_wallet_the_seed_alone_does_not_give() {
    let c = c();
    let words_twice = |shape: &Shape| {
        let mut a = Answers::defaults(shape);
        a.set_places(shape, 2);
        a.wallet[wallet::PAPER] = false;
        a
    };
    let plain = single_key();
    assert_eq!(check(&c, &plain, &words_twice(&plain)).lost, Lost::Yes);
    let other_account = Shape {
        seed_alone_fails: true,
        ..single_key()
    };
    assert_eq!(
        check(&c, &other_account, &words_twice(&other_account)).lost,
        Lost::No
    );
}

/// Invariant: A key loaded from shares or a master seed is neither on its own device nor a copy the plan counts, so no place lost is rebuilt from it.
/// Regression: The plan takes a seed not loaded from words for one kept on its own device, so a plan that keeps nothing of the key reads as rebuilding (main 5d6cd029d)
/// Owner: domain
#[test]
fn a_key_kept_as_shares_outside_the_plan_counts_for_no_check() {
    let c = c();
    let as_shares = wallet_of(
        1,
        vec![Seed {
            name: Text::of("a"),
            here: false,
            shares: true,
            passphrase: false,
            electrum: false,
        }],
    );
    let a = Answers::defaults(&as_shares);
    assert!(map(&c, &as_shares, &a).iter().all(|s| s.at != At::Away));
    assert_eq!(check(&c, &as_shares, &a).lost, Lost::No);
    // The same key on its own device is a copy kept apart.
    let own_device = wallet_of(1, vec![seed("a", false, false)]);
    let a = Answers::defaults(&own_device);
    assert!(map(&c, &own_device, &a).iter().any(|s| s.at == At::Away));
    assert_eq!(check(&c, &own_device, &a).lost, Lost::Yes);
}

/// Invariant: A share counts toward seeing the balance only with shares that together hold every key, never with the seed of the key it leaves off.
/// Regression: A share kept beside the seed of the key it leaves off counts as the whole description, though Restore does not join them, so the place reads as seeing the balance (main a6a29df1c)
/// Owner: domain
#[test]
fn a_share_beside_the_seed_it_leaves_off_is_not_the_description() {
    let c = c();
    let shape = wallet_of(
        2,
        vec![
            seed("a", true, false),
            seed("b", true, false),
            seed("c", true, false),
        ],
    );
    // Each share leaves one key off: share 0 holds keys 0 and 1, share 1
    // keys 1 and 2.
    let at_place = |holds: &[What]| {
        let at = At::Place(0);
        let mut a = Answers::defaults(&shape);
        a.set_map(vec![Spot {
            at,
            holds: holds.iter().map(|&w| (w, tag_of(at, w))).collect(),
        }]);
        alone(&c, &shape, &a, at).balance
    };
    assert_eq!(at_place(&[What::words(2), What::Share(0)]), Found::No);
    assert_eq!(at_place(&[What::Share(0), What::Share(1)]), Found::Yes);
}

/// Invariant: A hand-out of shares is called rebuilding only when every group of places was checked, above sixteen places as below.
/// Regression: The group check above sixteen places stops at its step budget and the plan is called rebuilding though not every group was checked (main 701604d8c)
/// Owner: domain
#[test]
fn a_hand_out_is_rebuilding_only_when_checked_whole() {
    let c = c();
    let three = wallet_of(
        2,
        vec![
            seed("a", true, false),
            seed("b", true, false),
            seed("c", true, false),
        ],
    );
    assert!(hand_out(&c, &three, &Answers::defaults(&three)).rebuilds);
    // Forty places, twenty to sign: far more groups than the budget.
    let seeds: Vec<Seed> = (0..40)
        .map(|i| seed(&format!("s{i}"), true, false))
        .collect();
    let forty = wallet_of(20, seeds);
    assert!(!hand_out(&c, &forty, &Answers::defaults(&forty)).rebuilds);
}

/// Invariant: A vault's stick moved to another place takes its checked date and its lost mark there.
/// Regression: The notes follow a move only for a thing kept on the place itself, so a vault's stick moved on the board loses its checked and lost marks (main 98d08da86)
/// Owner: domain
#[test]
fn a_vault_stick_moved_takes_its_marks_to_its_new_place() {
    let stick = What::VaultStick(0);
    let date = Text::of("2026-10-10");
    let notes = [
        Note::Checked(At::Place(0), stick, date.clone()),
        Note::Marked(At::Place(0), stick, Mark::Lost),
    ];
    let moved = notes_after(
        &notes,
        Edit::Move(At::Stick(0, 0), stick, At::Stick(1, 0)),
        &[],
    );
    let checked = Note::Checked(At::Place(1), stick, date);
    let lost = Note::Marked(At::Place(1), stick, Mark::Lost);
    assert_eq!(moved, [checked, lost]);
}

/// Invariant: A saved plan reads while one of its seeds is not loaded here, and that seed's vault ticks and passphrase row are written back as they were saved.
/// Regression: Reading the plan refuses a vault row that ticks a seed not loaded, or a passphrase row of such a seed, so the wallet shows no plan until that key is loaded (main 655f52209)
/// Owner: domain
#[test]
fn a_plan_reads_and_keeps_its_rows_for_a_seed_not_loaded() {
    let both = wallet_of(2, vec![seed("a", true, false), seed("b", true, true)]);
    let saved = text_of(&Answers::defaults(&both));
    let absent = wallet_of(2, vec![seed("a", true, false), seed("b", false, false)]);
    let read = Answers::from_text(&absent, &saved).expect("the plan reads with the seed absent");
    assert_eq!(text_of(&read), saved);
    // A plan of another wallet's shape is still refused.
    let three = wallet_of(
        2,
        vec![
            seed("a", true, false),
            seed("b", false, false),
            seed("c", false, false),
        ],
    );
    assert!(Answers::from_text(&three, &saved).is_none());
}

/// Invariant: How near a place brings a spend is searched within a bound, and a search cut short says so and reads as a place not known not to spend.
/// Regression: The search over groups of places has no step budget, so a plan of many places stalls, or a search stopped early reads as a place that cannot spend (main a8adf8a79)
/// Owner: domain
#[test]
fn a_places_reach_is_searched_within_a_bound_and_a_cut_search_says_so() {
    let c = c();
    // Forty seeds, all needed: a place's seed with every other place's
    // is a spend, and the groups below that are far past the bound.
    let seeds: Vec<Seed> = (0..40)
        .map(|i| seed(&format!("s{i}"), true, false))
        .collect();
    let shape = wallet_of(40, seeds);
    let a = Answers::defaults(&shape);
    let r = reach(&c, &shape, &a, 0).expect("place 0 keeps a seed");
    assert!(r.cut);
    assert_eq!(r.tag().1, AloneKind::CanSpend);
}

/// Invariant: A text file a lock wrote in the picture's place on a place's second stick is that stick's form when the plan is read back from its record, and a vault's stick before it is not marked.
/// Regression: The mark is kept by the stick's count among the place's sticks rather than on the item, so after a power-off the plan read from the vault says the picture on a stick that holds the text file, or marks the vault's stick (main 7125bb9a0)
/// Owner: domain
#[test]
fn a_text_file_written_on_a_second_stick_is_the_places_form_after_power_off() {
    let c = c();
    let silent = Shape {
        silent: true,
        ..single_key()
    };
    let making_text = Shape {
        text_files: true,
        ..silent.clone()
    };
    let said = Shape {
        said: true,
        ..silent.clone()
    };
    let picture = What::WalletFile(form::QR);
    let text = What::WalletFile(form::TEXT);
    // One place: a vault's stick first, the description's picture on the
    // place's second stick.
    let mut a = Answers::defaults(&silent);
    a.set_map(vec![
        Spot {
            at: At::Place(0),
            holds: Vec::new(),
        },
        Spot {
            at: At::Stick(0, 0),
            holds: vec![(What::VaultStick(0), Tag::Sealed)],
        },
        Spot {
            at: At::Stick(0, 1),
            holds: vec![(picture, Tag::Public)],
        },
    ]);
    a.wrote(&making_text);
    // After a power-off only the plan record in the vault is left.
    let back = Answers::from_text(&silent, &text_of(&a)).expect("the record reads");
    assert!(back.written_on(At::Stick(0, 1)));
    assert!(!back.written_on(At::Stick(0, 0)));
    let holds = |m: &[Spot], at: At| -> Vec<What> {
        m.iter()
            .filter(|s| s.at == at)
            .flat_map(|s| s.holds.iter().map(|h| h.0))
            .collect()
    };
    let m = map(&c, &said, &back);
    assert_eq!(holds(&m, At::Stick(0, 1)), [text]);
    assert_eq!(holds(&m, At::Stick(0, 0)), [What::VaultStick(0)]);
    let place = holds(&place_map(&c, &said, &back), At::Place(0));
    assert!(place.contains(&text) && !place.contains(&picture));
}
