//! The plan's saved text read back: what is accepted and what is refused.

use faraday_plan::{Answers, Seed, Shape};
use faraday_text::Text;

fn shape() -> Shape {
    Shape {
        m: 1,
        paths: Vec::new(),
        keys: 1,
        seeds: vec![Seed {
            name: Text::of("a"),
            here: true,
            shares: false,
            passphrase: false,
            electrum: false,
        }],
        splits: false,
        vaults: 0,
        seed_alone_fails: false,
        text_files: false,
        silent: false,
        said: false,
    }
}

fn saved() -> String {
    String::from(&*Answers::defaults(&shape()).to_text())
}

fn read(text: &str) -> Option<Answers> {
    Answers::from_text(&shape(), text)
}

fn with(extra: &str) -> String {
    format!("{}{extra}\n", saved())
}

/// Invariant: Lines a plan once carried that answer nothing now are read past, never refused.
/// Regression: A line an older Faraday wrote and this one retired is refused, so that wallet shows no plan.
/// Owner: domain
#[test]
fn lines_read_past_are_accepted() {
    for extra in [
        "held 0 x",
        "seals 1 2",
        "layers 3",
        "route 1",
        "preset 0",
        "preset 2",
        "custom 1",
        "part 0 0",
    ] {
        assert!(read(&with(extra)).is_some(), "{extra}");
    }
    assert!(read(&with("preset 2")).unwrap().custom);
    assert!(!read(&with("preset 0")).unwrap().custom);
}

/// Invariant: A line given twice in a saved plan reads as its last.
/// Regression: The reader refuses a repeated line or keeps its first, so a plan that states a row twice reads otherwise.
/// Owner: domain
#[test]
fn a_repeated_line_reads_as_the_last() {
    assert!(read(&with("split 1")).unwrap().split);
    assert!(read(&with("part 0 0\npart 0 0")).is_some());
}

/// Invariant: A saved plan with an unknown line or a malformed value is refused whole.
/// Regression: The reader skips a line it does not know or a value it cannot parse, so a damaged plan reads as another plan.
/// Owner: domain
#[test]
fn an_unknown_or_malformed_line_is_refused() {
    for extra in [
        "unknown 1",
        "bogus",
        "",
        "places 1 ",
        "places 1025",
        "places x",
        "seeds 100",
        "seeds 10x0",
        "bare 1,x",
        "omit x",
        "pass 5 1",
        "pass x 1",
        "sticks 10",
        "sticks x 1",
        "vault 0 x",
        "spot zz",
        "rotated 0 1 qqqq",
        "rotated 5 2 qqqq",
        "rotated 0 2",
        "part 0 5",
        "part x 0",
        "codex32 5 x",
    ] {
        assert!(read(&with(extra)).is_none(), "{extra:?}");
    }
}

fn without(text: &str, names: &[&str]) -> String {
    text.lines()
        .filter(|l| !names.contains(&l.split(' ').next().unwrap_or("")))
        .map(|l| format!("{l}\n"))
        .collect()
}

/// Invariant: A saved plan reads only with at least eight of its answer lines.
/// Regression: The count of answer lines a plan needs is lowered, so a fragment of a plan reads as a plan of defaults.
/// Owner: domain
#[test]
fn a_plan_needs_eight_answer_lines() {
    let text = saved();
    for name in [
        "seeds", "places", "split", "wallet", "software", "form", "omit", "sticks", "vault",
    ] {
        assert!(read(&without(&text, &[name])).is_some(), "without {name}");
    }
    for pair in [["seeds", "wallet"], ["places", "omit"], ["vault", "sticks"]] {
        assert!(read(&without(&text, &pair)).is_none(), "without {pair:?}");
    }
    assert!(read("").is_none());
}

/// Invariant: A spot keeping a codex32 string of an index its seed's set does not list makes the plan refused.
/// Regression: A spot's string is read without its index checked against the set, so a string that is not the set's counts toward rebuilding the seed.
/// Owner: domain
#[test]
fn a_spot_keeping_a_string_the_set_does_not_have_is_refused() {
    // Seed 0's set needs two strings and has indices 29 and 24.
    let set = "codex32 0 2 48 ac qprz 0";
    assert!(read(&with(&format!("{set}\nspot place0 x0.29 x0.24"))).is_some());
    assert!(read(&with(&format!("{set}\nspot place0 x0.29 x0.10"))).is_none());
}

/// Invariant: The vaults left out of keeping the plan read back as left out, and a plan leaving none out writes no line for them.
/// Regression: The line of vaults left out is written for every plan or not read back, so an older plan's text changes or a vault left out keeps the plan again.
/// Owner: domain
#[test]
fn the_vaults_left_out_of_keeping_the_plan_read_back_and_none_adds_no_line() {
    assert!(
        !saved().contains("unkept"),
        "a plan leaving none out is as before"
    );
    let mut a = Answers::defaults(&shape());
    a.set_keeps_plan(2, false);
    a.set_keeps_plan(1, false);
    let text = String::from(&*a.to_text());
    assert!(text.contains("unkept 1,2\n"));
    let back = read(&text).expect("the plan reads");
    assert!(back.keeps_plan(0) && !back.keeps_plan(1) && !back.keeps_plan(2));
    assert_eq!(back.to_text().as_str(), text);
    assert!(read(&with("unkept 1,x")).is_none());
}

/// Invariant: A codex32 set recorded as rotated away reads only with an identifier of codex32's characters that is not the seed's set in use.
/// Regression: The rotated set's identifier is not checked against the set in use, so a save takes out the strings of the set the person keeps.
/// Owner: domain
#[test]
fn a_set_rotated_away_is_never_the_set_in_use() {
    let set = "codex32 0 2 48 ac qprz 0";
    let back = read(&with(&format!("{set}\nrotated 0 2 qqqq"))).expect("an old set reads");
    assert_eq!(back.rotated, [(0, 2, *b"qqqq")]);
    assert!(read(&with(&format!("{set}\nrotated 0 2 qprz"))).is_none());
    // The rotated line may come before the set's own.
    assert!(read(&with(&format!("rotated 0 2 qprz\n{set}"))).is_none());
    assert!(read(&with("rotated 0 2 abcd")).is_none());
}

/// Invariant: A saved plan that gives one seed two sets of the same kind is refused.
/// Regression: A second set line of a seed is read beside the first, so the plan counts strings, parts or shares of a set that is not the seed's.
/// Owner: domain
#[test]
fn a_seed_given_two_sets_of_one_kind_is_refused() {
    for line in [
        "codex32 0 2 48 ac qprz 0",
        "xor 0 01010100,01010101",
        "slip39 0 5 0 1 2/3:0,1,2",
    ] {
        assert!(read(&with(line)).is_some(), "{line}");
        assert!(read(&with(&format!("{line}\n{line}"))).is_none(), "{line}");
    }
}

/// Invariant: A codex32 split the plan was still to make, saved by an earlier plan, is dropped when read, and the rest of the plan reads as written.
/// Regression: The split to be made is read as a set the seed has, or the whole plan is refused, so a wallet saved then shows no plan (`docs/CODEX32.md` §9.2).
/// Owner: domain
#[test]
fn a_codex32_split_still_to_make_is_dropped_and_the_rest_reads() {
    let back = read(&with("codex32 0 2 48 ac - 0")).expect("the plan reads");
    assert!(back.c32(0).is_none());
    assert_eq!(back.to_text().as_str(), saved());
    assert!(read(&with("codex32 1 2 48 ac - 0")).is_none());
}

/// Invariant: A plan kept for a wallet whose keys came in another order reads with each seed's passphrase row, set and copies under the seed's new number.
/// Regression: Renumbering moves the spot lines' copies but not a line that starts with the seed, so a passphrase or a set is read as another key's.
/// Owner: domain
#[test]
fn a_plan_renumbered_for_keys_in_another_order_keeps_each_seed_its_own() {
    use faraday_plan::{At, Spot, Tag, What, renumber_seeds};
    let seeds = |pass: [bool; 2]| Shape {
        m: 2,
        keys: 2,
        seeds: (0..2)
            .map(|i| Seed {
                name: Text::of(&format!("s{i}")),
                here: true,
                shares: false,
                passphrase: pass[i],
                electrum: false,
            })
            .collect(),
        ..shape()
    };
    let (was, now) = (seeds([false, true]), seeds([true, false]));
    let mut a = Answers::defaults(&was);
    a.set_map(vec![Spot {
        at: At::Place(0),
        holds: vec![(What::words(0), Tag::Secret)],
    }]);
    let text = format!("{}codex32 0 2 48 ac qprz 0\n", &*a.to_text());
    assert!(Answers::from_text(&was, &text).is_some());
    let moved = renumber_seeds(&text, &[1, 0]).expect("renumbers");
    let back = Answers::from_text(&now, &moved).expect("reads for the keys' new order");
    assert!(!back.pass[0].is_empty() && back.pass[1].is_empty());
    assert!(back.c32(0).is_none() && back.c32(1).is_some());
    let place = &back.map.as_ref().expect("a map")[0];
    assert_eq!(place.holds, [(What::words(1), Tag::Secret)]);
}

/// Invariant: A plan read from a vault is saved again only in a form that reads again.
/// Regression: A passphrase seed's emptied places row is read, and the plan is then saved as one that no longer opens.
/// Owner: domain
/// A plan read from a vault file is written in a form that reads again.
#[test]
fn a_plan_read_is_saved_in_a_form_that_opens_again() {
    let shape = Shape {
        seeds: vec![Seed {
            name: Text::of("a"),
            here: true,
            shares: false,
            passphrase: true,
            electrum: false,
        }],
        ..shape()
    };
    let mut plan = Answers::defaults(&shape);
    plan.set_places(&shape, 1);
    let saved = String::from(&*plan.to_text());
    assert!(Answers::from_text(&shape, &saved).is_some());
    let pass_line = saved
        .lines()
        .find(|l| l.starts_with("pass "))
        .expect("a passphrase seed here has its places");
    // Its places row emptied is not one this wallet's plan writes: refused,
    // not read and then saved as a plan that no longer opens.
    let emptied = saved.replace(pass_line, "pass 0 ");
    assert!(Answers::from_text(&shape, &emptied).is_none());
}

// ---------------------------------------------------------------------
// The text file written in the picture's place: the item's own mark
// ---------------------------------------------------------------------

mod written {
    use super::*;
    use faraday_crypto::work::Compute;
    use faraday_plan::{
        At, Edit, Spot, Tag, What, edited, form, map, stored_map, wallet, with_added,
    };

    /// A silent payments wallet's shape: the one whose plan carries marks.
    fn silent_shape() -> Shape {
        Shape {
            silent: true,
            ..shape()
        }
    }

    fn read(text: &str) -> Option<Answers> {
        Answers::from_text(&silent_shape(), text)
    }

    fn text_shape() -> Shape {
        Shape {
            text_files: true,
            ..silent_shape()
        }
    }

    fn said_shape() -> Shape {
        Shape {
            said: true,
            ..silent_shape()
        }
    }

    #[expect(clippy::disallowed_methods, reason = "a mint: the plan text's tests")]
    fn c() -> Compute {
        Compute::new(faraday_crypto::work::Hooks {
            count: |_| {},
            stop: || false,
            progress: |_, _| {},
        })
    }

    fn picture() -> What {
        What::WalletFile(form::QR)
    }

    fn spot(at: At, holds: &[What]) -> Spot {
        Spot {
            at,
            holds: holds.iter().map(|&w| (w, Tag::Public)).collect(),
        }
    }

    /// A plan of `places` places, each with a stick of the picture, and
    /// the picture's form on.
    fn plan(places: usize) -> Answers {
        let mut a = Answers::defaults(&shape());
        let mut m = Vec::new();
        for p in 0..places {
            m.push(spot(At::Place(p), &[]));
            m.push(spot(At::Stick(p, 0), &[picture()]));
        }
        a.set_map(m);
        a
    }

    fn marked(a: &Answers, at: At) -> bool {
        a.written_on(at)
    }

    fn saved_map(a: &Answers) -> Vec<Spot> {
        stored_map(&shape(), a)
    }

    fn after(a: &mut Answers, edit: Edit) {
        let m = edited(&saved_map(a), edit, &[]);
        a.set_map(m);
    }

    fn holds(a: &Answers, shape: &Shape, at: At) -> Vec<What> {
        map(&c(), shape, a)
            .into_iter()
            .filter(|s| s.at == at)
            .flat_map(|s| s.holds.into_iter().map(|h| h.0))
            .collect()
    }

    /// Invariant: A plan marked where a lock wrote the text file in the picture's place reads back with its marks, and an unmarked plan's text is as before.
    /// Regression: The mark is not written or not read back, or an unmarked plan's text changes, so an older Faraday refuses a plan it read before.
    /// Owner: domain
    #[test]
    fn a_marked_plan_round_trips_and_an_unmarked_plans_text_is_as_before() {
        let mut a = plan(2);
        let before = String::from(&*a.to_text());
        assert!(!before.contains("+txt"));
        a.wrote(&text_shape());
        let text = String::from(&*a.to_text());
        // Both sticks carry the mark; nothing else of the text changes.
        assert_eq!(text.matches("walletqr+txt").count(), 2);
        assert_eq!(text.replace("+txt", ""), before);
        let back = read(&text).expect("the marked plan reads");
        assert!(marked(&back, At::Stick(0, 0)) && marked(&back, At::Stick(1, 0)));
        assert_eq!(String::from(&*back.to_text()), text);
    }

    /// Invariant: A text-file mark is read only on a stick's description picture or the software's or the files' description, and refused on anything else.
    /// Regression: The reader takes the mark on any item, so a crafted plan marks a sheet or another file as written as the text file.
    /// Owner: domain
    #[test]
    fn a_mark_anywhere_but_a_stick_picture_or_the_softwares_description_is_refused() {
        let mut a = plan(1);
        a.wrote(&text_shape());
        let good = String::from(&*a.to_text());
        assert!(read(&good).is_some());
        // The same mark on another item, twice, and on the software's
        // description on a stick.
        for (from, to) in [
            ("walletqr+txt", "sheet+txt"),
            ("walletqr+txt", "walletqr+txt+txt"),
            ("walletqr+txt", "wallet+txt"),
        ] {
            assert!(read(&good.replace(from, to)).is_none(), "{to}");
        }
        let on_place = good.replace("spot stick0.0 walletqr+txt", "spot place0 walletqr+txt");
        assert_ne!(on_place, good);
        assert!(read(&on_place).is_none());
        // The software's description and a stick of files take it; a
        // sheet on the files stick does not.
        let soft = with("spot software wallet+txt");
        assert!(read(&soft).is_some());
        assert!(read(&with("spot software sheet+txt")).is_none());
        assert!(read(&with("spot files wallet+txt")).is_some());
        assert!(read(&with("spot files walletqr+txt")).is_none());
    }

    /// Invariant: A text-file mark in the plan of a wallet that is not a silent payments wallet is refused.
    /// Regression: The mark is read for any wallet, so an ordinary wallet's plan carries a form it never wrote.
    /// Owner: domain
    #[test]
    fn a_mark_in_the_plan_of_a_wallet_that_is_not_silent_is_refused() {
        let mut a = plan(1);
        a.wrote(&text_shape());
        let marked_text = String::from(&*a.to_text());
        assert!(read(&marked_text).is_some());
        assert!(Answers::from_text(&shape(), &marked_text).is_none());
    }

    /// Invariant: While a backup is said a marked stick reads as the text file and an unmarked one as the picture, and what is made follows the chosen form alone.
    /// Regression: The mark decides what the next backup makes, or the map carries the mark itself instead of the text file.
    /// Owner: domain
    #[test]
    fn said_reads_the_text_file_on_the_marked_stick_and_made_reads_the_picture() {
        let mut a = plan(2);
        a.wrote(&text_shape());
        // The second stick's text file is cleared by a later lock, the
        // first stays: only the first is marked.
        let mut m = saved_map(&a);
        m[3].holds[0].1 = Tag::Public;
        a.set_map(m);
        let text = What::WalletFile(form::TEXT);
        assert_eq!(holds(&a, &said_shape(), At::Stick(0, 0)), [text]);
        assert_eq!(holds(&a, &said_shape(), At::Stick(1, 0)), [picture()]);
        // Made: the chosen form alone decides, marks or not.
        assert_eq!(holds(&a, &shape(), At::Stick(0, 0)), [picture()]);
        assert_eq!(holds(&a, &shape(), At::Stick(1, 0)), [picture()]);
        // The plan's map never shows the mark.
        assert!(
            map(&c(), &said_shape(), &a)
                .iter()
                .all(|s| s.holds.iter().all(|h| h.1 != Tag::PublicText))
        );
    }

    /// Invariant: A text-file mark follows its item when a place or a stick before it is removed or cleared, or a file is added before it.
    /// Regression: The mark is kept by position, so an edit before the marked stick moves the mark to another stick.
    /// Owner: domain
    #[test]
    fn the_mark_follows_its_item_through_the_edits_that_move_it() {
        // An earlier place removed: the later stick is stick 0 of place 0.
        let mut a = plan(2);
        a.wrote(&text_shape());
        let mut m = saved_map(&a);
        m[1].holds[0].1 = Tag::Public;
        a.set_map(m);
        assert!(marked(&a, At::Stick(1, 0)) && !marked(&a, At::Stick(0, 0)));
        let mut removed = a.clone();
        after(&mut removed, Edit::RemovePlace(0));
        assert!(marked(&removed, At::Stick(0, 0)));
        // An earlier stick cleared.
        let mut cleared = plan(1);
        let mut m = saved_map(&cleared);
        m.insert(2, spot(At::Stick(0, 1), &[picture()]));
        cleared.set_map(m);
        cleared.wrote(&text_shape());
        after(&mut cleared, Edit::Clear(At::Stick(0, 0)));
        assert!(marked(&cleared, At::Stick(0, 0)));
        assert!(!marked(&cleared, At::Stick(0, 1)));
        // A vault's stick put before the marked stick, and taken off.
        let mut vault = plan(1);
        let mut m = saved_map(&vault);
        m.insert(1, spot(At::Stick(0, 0), &[What::VaultStick(0)]));
        m[2].at = At::Stick(0, 1);
        vault.set_map(m);
        vault.wrote(&text_shape());
        assert!(marked(&vault, At::Stick(0, 1)));
        after(&mut vault, Edit::Drop(At::Stick(0, 0), What::VaultStick(0)));
        assert!(marked(&vault, At::Stick(0, 0)));
        // A file added on an earlier stick.
        let mut file = plan(1);
        let mut m = saved_map(&file);
        m.insert(1, spot(At::Stick(0, 0), &[What::seed_file(0)]));
        m[2].at = At::Stick(0, 1);
        file.set_map(m);
        file.wrote(&text_shape());
        after(&mut file, Edit::Add(At::Stick(0, 0), What::Passphrase(0)));
        assert!(file.written_text());
        assert!(
            saved_map(&file)
                .iter()
                .any(|s| s.holds.contains(&(picture(), Tag::PublicText)))
        );
    }

    /// Invariant: A text-file mark goes with its item when the item is dropped, cleared or moved, and a picture put back is unmarked.
    /// Regression: The mark stays at the spot after its item goes, so a new picture there reads as the text file.
    /// Owner: domain
    #[test]
    fn the_mark_goes_with_the_item_dropped_cleared_or_moved() {
        let marked_plan = || {
            let mut a = plan(2);
            a.wrote(&text_shape());
            a
        };
        let mut dropped = marked_plan();
        after(&mut dropped, Edit::Drop(At::Stick(0, 0), picture()));
        assert!(!marked(&dropped, At::Stick(0, 0)));
        assert!(marked(&dropped, At::Stick(1, 0)));
        let mut cleared = marked_plan();
        after(&mut cleared, Edit::Clear(At::Stick(0, 0)));
        assert!(!marked(&cleared, At::Stick(0, 0)) && marked(&cleared, At::Stick(1, 0)));
        // Moved to another stick: nothing is written there yet.
        let mut moved = plan(2);
        moved.wrote(&text_shape());
        after(
            &mut moved,
            Edit::Move(At::Stick(0, 0), picture(), At::Stick(1, 1)),
        );
        assert!(
            saved_map(&moved)
                .iter()
                .any(|s| s.at == At::Stick(1, 1) && s.holds == [(picture(), Tag::Public)])
        );
        assert!(marked(&moved, At::Stick(1, 0)));
        // Put back after it was dropped: a new item, the picture.
        let mut again = marked_plan();
        after(&mut again, Edit::Drop(At::Stick(1, 0), picture()));
        let m = with_added(&saved_map(&again), At::Stick(1, 0), picture());
        again.set_map(m);
        assert!(!marked(&again, At::Stick(1, 0)));
    }

    /// Invariant: A lock that makes the picture clears every text-file mark, and a lock leaves an ordinary wallet's plan unchanged.
    /// Regression: A lock keeps an earlier lock's mark, so a stick written again as a picture reads as the text file.
    /// Owner: domain
    #[test]
    fn a_lock_that_makes_the_picture_clears_the_mark_and_an_ordinary_plan_is_unchanged() {
        let mut a = plan(2);
        a.wrote(&text_shape());
        assert!(a.written_text());
        a.wrote(&shape());
        assert!(!a.written_text());
        // An ordinary wallet's plan, with a map and without: the same bytes.
        let mut with_map = plan(2);
        let was = String::from(&*with_map.to_text());
        with_map.wrote(&shape());
        assert_eq!(String::from(&*with_map.to_text()), was);
        let mut none = Answers::defaults(&shape());
        let was = String::from(&*none.to_text());
        none.wrote(&shape());
        assert_eq!(String::from(&*none.to_text()), was);
    }

    /// Invariant: A plan with no stored map gets one only to carry the software's mark, and what it keeps and maps is the same.
    /// Regression: Marking a plan with no stored map changes what it keeps, or leaves the software's description unmarked.
    /// Owner: domain
    #[test]
    fn an_old_software_plan_without_a_map_is_marked_and_its_plan_is_the_same() {
        let mut a = Answers::defaults(&shape());
        a.wallet[wallet::SOFTWARE] = true;
        a.wallet[wallet::FILES] = false;
        a.form = [false, false];
        assert!(a.map.is_none());
        let strip = |m: Vec<Spot>| -> Vec<Spot> {
            m.into_iter()
                .map(|mut s| {
                    for h in &mut s.holds {
                        h.1 = if h.1 == Tag::PublicText {
                            Tag::Public
                        } else {
                            h.1
                        };
                    }
                    s
                })
                .collect()
        };
        let before = saved_map(&a);
        let made_before = map(&c(), &shape(), &a);
        a.wrote(&text_shape());
        assert!(a.map.is_some());
        assert!(marked(&a, At::Software));
        assert_eq!(strip(saved_map(&a)), before);
        assert_eq!(map(&c(), &shape(), &a), made_before);
        // Said, the software reads the text file; the record reads back.
        assert!(a.form_in(&said_shape())[form::TEXT]);
        assert!(!a.form_in(&shape())[form::TEXT]);
        let back = read(&String::from(&*a.to_text())).expect("reads");
        assert!(marked(&back, At::Software));
    }
}

/// Invariant: One plan is told the same whatever order the wallet's keys are in, whatever keys a save says wait for their backup and however many rows with no vault it was written with, and another plan of the wallet is told apart.
/// Regression: A vault's plan was told by its wallet alone, so one that named places since changed passed for the plan; compared as text, the same plan kept for the other key order would never pass, and one written with a key more had another row and its vault's sticks were never written.
/// Owner: domain
#[test]
fn a_plan_is_told_by_what_it_says() {
    use faraday_plan::renumber_seeds;
    use faraday_plan::text::{plan_digest, same_plan};
    let mut shape = shape();
    shape.keys = 2;
    shape.seeds.push(Seed {
        name: Text::of("b"),
        here: true,
        shares: false,
        passphrase: true,
        electrum: false,
    });
    let mut answers = Answers::defaults(&shape);
    answers.map = Some(vec![faraday_plan::Spot {
        at: faraday_plan::At::Vault(0),
        holds: vec![
            (faraday_plan::What::Seed(0), faraday_plan::Tag::Sealed),
            (faraday_plan::What::Seed(1), faraday_plan::Tag::Sealed),
        ],
    }]);
    let text = answers.to_text();
    let moved = renumber_seeds(&text, &[1, 0]).expect("renumbers");
    let (ab, ba) = (
        [Text::of("a"), Text::of("b")],
        [Text::of("b"), Text::of("a")],
    );
    let told = plan_digest(&text, &ab);
    assert_eq!(plan_digest(&moved, &ba), told);
    assert_eq!(plan_digest(&format!("{}held b\n", &*text), &ab), told);
    let back = renumber_seeds(&moved, &[1, 0]).expect("renumbers");
    assert!(same_plan(&back, &text));
    let more = format!("{}vault 2 00\nsticks 2 000\n", &*text);
    assert_eq!(plan_digest(&more, &ab), told, "a row with no vault");
    assert_ne!(
        plan_digest(&format!("{}vault 2 01\n", &*text), &ab),
        told
    );
    assert_ne!(plan_digest(&text, &ba), told, "another seed's places");
    answers.places += 1;
    assert_ne!(plan_digest(&answers.to_text(), &ab), told);
}

/// Invariant: A plan made while its key was not loaded reads back as it was once the key is: no vault and no place of the passphrase that nobody ticked, and it is told as the plan the vault keeps.
/// Regression: The rows it had not were read as a new plan's, so after the lock the backup held another plan than its vaults and their sticks were refused for good; a passphrase's row had a new plan's length, and the plan did not read at all.
/// Owner: domain
#[test]
fn a_plan_with_no_row_of_a_key_reads_back_as_it_was() {
    use faraday_plan::text::plan_digest;
    let without = shape();
    let mut with = shape();
    with.seeds[0].passphrase = true;
    let mut answers = Answers::defaults(&without);
    answers.vaults.clear();
    let text = answers.to_text();
    let back = Answers::from_text(&with, &text).expect("reads");
    assert!(back.vaults.iter().chain(&back.pass).flatten().all(|t| !t));
    let seeds = [Text::of("a")];
    let told = plan_digest(&text, &seeds);
    assert_eq!(plan_digest(&back.to_text(), &seeds), told);
}
