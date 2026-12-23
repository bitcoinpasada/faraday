//! Orders of steps that reviews found: each by presses, held against the seven rules and what the
//! person would see. The drawn runs reach them too, but seldom.

use faraday_backup::board::{BoardPress, Chip, Thing, Zone};
use faraday_plan::Item;

use crate::model::{Model, Setup};
use crate::read::Kept;
use crate::steps::{Past, Step};
use crate::truth::{Come, Had, Stored, Wallet};

/// The next thing the backup asks for, done as a careful person does it: strings typed from their
/// paper, the first free vault, a yes to what is asked.
const NEXT: Step = Step::Next(161);

/// The device with those vaults and keys, Back up begun on the stored plan and its checklist made.
fn begun(wallet: Wallet, home: Vec<Had>, office: Vec<Had>, come: [Come; 3]) -> Model {
    let setup = Setup {
        wallet,
        held: false,
        had: [home, office],
        come,
        lost: false,
        past: Past::default(),
    };
    let mut model = Model::start(&setup);
    model.step(Step::Begin);
    model.step(NEXT);
    model
}

/// Whether the item `item` stands done; `None` where it is not listed.
fn done(model: &mut Model, item: Item) -> Option<bool> {
    let rows = model.look().said.rows;
    rows.iter().find(|r| r.0 == item).map(|r| r.1)
}

/// `NEXT` until `end` says so, at most `most` times.
fn until(model: &mut Model, most: usize, end: impl Fn(&mut Model) -> bool) {
    for _ in 0..most {
        if end(model) {
            return;
        }
        model.step(NEXT);
    }
    let rows = model.look().said.rows;
    assert!(end(model), "not reached: {rows:?} {:?}", model.told());
}

fn faults(model: &Model) -> Vec<(u8, String)> {
    model
        .faults
        .iter()
        .map(|f| (f.rule, f.what.clone()))
        .collect()
}

/// Invariant: A key loaded from two of its strings tells an older set's third, under the same header, from the plan's: the vault's item stays to do until the plan's string is typed from its paper and put in its place, and the backup reaches its end.
/// Regression: Where the session did not hold the string nothing was compared, so the old one counted as the plan's by its name and went onto the stick; and a string typed in its item never reached a vault.
/// Owner: app
#[test]
fn an_old_string_of_the_same_name_is_not_the_plans() {
    let come = [Come::Without(1), Come::Whole, Come::Whole];
    let plan = vec![Had::Plan(Stored::StringC)];
    let mut model = begun(Wallet::Codex32, vec![Had::Old(1)], plan, come);
    until(&mut model, 6, |m| done(m, Item::Vault(0)) == Some(true));
    assert_eq!(faults(&model), []);
    model.finish();
    assert!(
        model.finished && model.faults.is_empty(),
        "{:?}",
        faults(&model)
    );
}

/// Invariant: The string of the plan's set that only its vault keeps is proved by the others and asks nothing of the person, though its key was loaded without it.
/// Regression: A string the session does not hold was asked to be typed from a paper there is none of.
/// Owner: app
#[test]
fn the_plans_own_string_is_proved_by_the_others() {
    let come = [Come::Without(1), Come::Whole, Come::Whole];
    let plan = vec![Had::Plan(Stored::StringC)];
    let mut model = begun(Wallet::Codex32, vec![Had::String(1)], plan, come);
    until(&mut model, 3, |m| done(m, Item::Vault(0)) == Some(true));
    assert_eq!(done(&mut model, Item::Vault(0)), Some(true));
    assert_eq!(faults(&model), []);
}

/// Invariant: An older copy of a vault, with an older set's string, locked by itself after Lock and write with no key loaded, goes onto no stick.
/// Regression: With no key every string was told by its name, so the older file was the last sealing of its vault and the stick took it.
/// Owner: app
#[test]
fn an_older_copy_locked_after_the_lock_is_not_written() {
    let come = [Come::Whole; 3];
    let plan = vec![Had::Plan(Stored::StringC)];
    let mut model = begun(Wallet::Codex32, vec![Had::Old(1)], plan, come);
    until(&mut model, 12, |m| m.look().flow.is_some());
    model.step(Step::Behind(0));
    let why = model.look().flow.expect("the flow").why;
    assert!(why[0].is_some(), "the first vault's stick is refused");
    for _ in 0..3 {
        model.step(NEXT);
    }
    assert_eq!(faults(&model), []);
}

/// Invariant: A string of a set rotated away is named on the item of the vault it stays in while its key is not loaded, and the next save takes it out once the key is.
/// Regression: It stayed, the item read done, and nothing said so.
/// Owner: app
#[test]
fn a_rotated_sets_string_is_named_until_its_key_is_loaded() {
    let come = [Come::Absent, Come::Whole, Come::Absent];
    let plan = vec![Had::Plan(Stored::SecondSeed)];
    let mut model = begun(Wallet::Mixed, vec![Had::Gone(1)], plan, come);
    until(&mut model, 6, |m| done(m, Item::Vault(0)) == Some(true));
    assert_eq!(faults(&model), []);
    assert_eq!(model.named(0), ["string 0 c, rotated away"]);
    model.step(Step::Load(0));
    assert_eq!(done(&mut model, Item::Vault(0)), Some(false));
    until(&mut model, 12, |m| done(m, Item::Vault(0)) == Some(true));
    let strings = model.holds("home.kdbx").iter();
    assert_eq!(strings.filter(|k| matches!(k, Kept::String(_))).count(), 0);
}

/// Invariant: A key that comes once the checklist is made, with a passphrase the plan keeps nowhere, is asked of the plan again: Lock and write is refused with that line until the plan is changed.
/// Regression: The plan was asked at Make the checklist alone, so the backup ended with the words of a seed and its passphrase in no place.
/// Owner: app
#[test]
fn a_key_that_comes_late_is_asked_of_the_plan() {
    let come = [Come::Absent, Come::Whole, Come::Whole];
    let mut model = begun(Wallet::Multisig, Vec::new(), Vec::new(), come);
    model.step(Step::Load(0));
    until(&mut model, 16, |m| {
        let rows = m.look().said.rows;
        !rows.is_empty() && rows.iter().all(|r| r.1 || r.0 == Item::Sticks)
    });
    for _ in 0..3 {
        model.step(NEXT);
    }
    assert_eq!(faults(&model), []);
}

/// Invariant: A passphrase taken off the plan while its key is out is asked for again: the backup does not end with it nowhere.
/// Regression: Only the seeds whose keys were here were asked, and never again once the key was back.
/// Owner: app
#[test]
fn a_key_that_goes_and_comes_back_is_asked_of_the_plan() {
    let setup = Setup {
        wallet: Wallet::Passphrase,
        held: false,
        had: [Vec::new(), Vec::new()],
        come: [Come::Whole; 3],
        lost: false,
        past: Past::default(),
    };
    let mut model = Model::start(&setup);
    for step in [
        Step::Begin,
        Step::Remove(0),
        Step::Ready(1),
        NEXT,
        Step::Load(0),
    ] {
        model.step(step);
    }
    for _ in 0..12 {
        model.step(NEXT);
    }
    assert_eq!(faults(&model), []);
}

/// Invariant: Typing the one string a vault waits for is enough where the key was loaded with the others: it is kept, its item is done and the next save takes it.
/// Regression: The string was proved only with others typed in the same item, so typed alone it reached nothing; then it was kept and its item stood undone before the vault's.
/// Owner: app
#[test]
fn the_one_string_asked_for_is_enough() {
    let come = [Come::Without(1), Come::Whole, Come::Whole];
    let mut model = asked_for_c(Vec::new(), come);
    model.step(Step::Next(33));
    assert_eq!(done(&mut model, Item::Codex32(0)), Some(true));
    model.step(NEXT);
    assert_eq!(done(&mut model, Item::Vault(0)), Some(true));
    assert_eq!(faults(&model), []);
}

/// The plan with string C in a vault, the strings on paper skipped in their item; the next step is
/// the save of that vault. The person types no more than is asked.
fn asked_for_c(home: Vec<Had>, come: [Come; 3]) -> Model {
    let plan = vec![Had::Plan(Stored::StringC)];
    let mut model = begun(Wallet::Codex32, home, plan, come);
    model.sparing = true;
    for _ in 0..3 {
        if done(&mut model, Item::Codex32(0)) != Some(true) {
            model.step(Step::Next(33));
        }
    }
    assert_eq!(done(&mut model, Item::Codex32(0)), Some(true));
    model
}

/// The place of string C.
const C: usize = 24;

/// Invariant: Strings typed from an older bundle of the same name are not the plan's while the key's own are here: none reads checked, none takes the place of one the session holds, and none goes into a vault.
/// Regression: Typed strings proved each other, so the old ones read checked, replaced the key's and went into the vault as the plan's.
/// Owner: app
#[test]
fn strings_of_an_older_bundle_prove_nothing_beside_the_keys_own() {
    let come = [Come::Without(1), Come::Whole, Come::Whole];
    let mut model = asked_for_c(vec![Had::Old(1)], come);
    // C alone, then the whole bundle.
    model.type_old(Some(C));
    model.type_old(None);
    model.step(Step::Current(0));
    assert_eq!(faults(&model), []);
    assert_ne!(done(&mut model, Item::Vault(0)), Some(true));
    model.sparing = false;
    model.finish();
    assert!(
        model.finished && model.faults.is_empty(),
        "{:?}",
        faults(&model)
    );
}

/// Invariant: A paper of an older bundle does not read checked where the session holds that string of the set as it is now.
/// Regression: Two old papers rebuilt the key between them and read checked, though the vault's third string goes with neither.
/// Owner: app
#[test]
fn an_older_paper_differs_from_the_keys_own_string() {
    let plan = vec![Had::Plan(Stored::StringC)];
    let mut model = begun(Wallet::Codex32, Vec::new(), plan, [Come::Whole; 3]);
    model.step(NEXT);
    model.type_old(None);
    model.step(Step::Current(0));
    assert_eq!(faults(&model), []);
}

/// Invariant: A stick that stays in while its vault is locked again without what the plan puts there, and then put right, is written again without being pulled.
/// Regression: Only a stick put in or pulled was read, so the card asked for the stick that was in and nothing went on.
/// Owner: app
#[test]
fn a_stick_left_in_is_read_again() {
    let setup = Setup {
        wallet: Wallet::Words,
        held: false,
        had: [Vec::new(), Vec::new()],
        come: [Come::Whole; 3],
        lost: false,
        past: Past::default(),
    };
    let mut model = Model::start(&setup);
    model.step(Step::Begin);
    model.step(Step::Ready(0));
    let written = |m: &mut Model| {
        let flow = m.look().flow;
        flow.is_some_and(|f| f.sticks.iter().any(Option::is_some))
    };
    until(&mut model, 14, written);
    model.behind = true;
    model.step(Step::Behind(0));
    assert!(
        !written(&mut model),
        "the older copy takes its stick's mark"
    );
    // The good copy is locked again, then the stick that is in takes its Continue.
    model.step(NEXT);
    model.step(NEXT);
    assert!(written(&mut model), "the stick is in");
    assert_eq!(faults(&model), []);
}

/// Invariant: A record of an Electrum seed with its extension is named on the item of the vault whose plan wants the seed alone, though the key here was loaded without the extension.
/// Regression: What the session did not know of the key was not looked for in the vault, so the item read done over the seed and its extension together and said nothing.
/// Owner: app
#[test]
fn an_extension_beside_its_seed_is_named() {
    let setup = Setup {
        wallet: Wallet::Electrum,
        held: false,
        had: [
            vec![Had::Bare(0), Had::Seed(0)],
            vec![Had::Bare(0), Had::Wallet],
        ],
        come: [Come::Absent; 3],
        lost: false,
        past: Past::default(),
    };
    let mut model = Model::start(&setup);
    model.step(Step::Begin);
    model.step(Step::Ready(0));
    until(&mut model, 6, |m| done(m, Item::Vault(0)) == Some(true));
    assert_eq!(faults(&model), []);
    assert_eq!(model.named(0), ["passphrase 0 beside its words"]);
}

/// Back up with the key loaded from one bundle, papers A and D typed back from it and checked, then
/// the key removed and loaded from the other bundle as `come` says (`Model`'s numbers).
fn loaded_from_the_other(come: u32) -> Model {
    let plan = vec![Had::Plan(Stored::StringC)];
    let from = [Come::Without(1), Come::Whole, Come::Whole];
    let mut model = begun(Wallet::Codex32, Vec::new(), plan, from);
    until(&mut model, 3, |m| done(m, Item::Codex32(0)) == Some(true));
    assert_eq!(model.look().said.checked.len(), 2);
    model.sparing = true;
    model.step(Step::Other(come << 8));
    model
}

/// Invariant: Papers that read checked beside one key no longer do once that key is removed and loaded from another set of its name: they are to type again.
/// Regression: What was checked of a seed's strings outlived its key, so old papers went on reading checked and the backup ended on two that go with neither the key nor the vault's string.
/// Owner: app
#[test]
fn what_was_checked_goes_with_the_key() {
    let mut model = loaded_from_the_other(5);
    assert_eq!(model.look().said.checked, []);
    assert_eq!(done(&mut model, Item::Codex32(0)), Some(false));
    assert_eq!(faults(&model), []);
}

/// Invariant: Strings typed back beside one key are not given to the next: the one string its vault waits for is typed, kept and saved.
/// Regression: The strings typed before the key was removed went along with the right one, one of them differed from the new key's, and none was kept, however often it was typed.
/// Owner: app
#[test]
fn what_was_typed_goes_with_the_key() {
    let mut model = loaded_from_the_other(4);
    for _ in 0..4 {
        if done(&mut model, Item::Codex32(0)) != Some(true) {
            model.step(Step::Next(33));
        }
    }
    until(&mut model, 3, |m| done(m, Item::Vault(0)) == Some(true));
    assert_eq!(faults(&model), []);
}

/// Invariant: A vault the plan puts a string in is done only while it is open; past the lock, its key loaded from another set of the same name, no checklist is made that could read it done.
/// Regression: Done was carried over the lock as a mark, so a vault nobody had opened read done beside papers typed back from the other set, which do not go with its string.
/// Owner: app
#[test]
fn a_vault_with_a_string_is_done_only_while_it_is_open() {
    let vault = Item::Vault(0);
    let plan = vec![Had::Plan(Stored::StringC)];
    let mut model = begun(Wallet::Codex32, Vec::new(), plan, [Come::Whole; 3]);
    until(&mut model, 6, |m| done(m, vault) == Some(true));
    let home = |m: &mut Model| m.look().open.iter().position(|o| o.id[31] == 0x31);
    let at = home(&mut model).expect("Home is open");
    model.step(Step::LockOne(at as u32));
    assert_eq!(done(&mut model, vault), Some(false));
    until(&mut model, 12, |m| m.look().flow.is_some());
    model.step(Step::Other(768));
    assert!(model.other_past);
    assert_eq!(faults(&model), []);
}

/// Invariant: A key without words that the plan puts in a vault is still to be put there once it is removed: the vault's item is not done without it.
/// Regression: Such a key counted for the plan only while it was loaded, so the vault's item read done over a vault without the seed.
/// Owner: app
#[test]
fn a_wordless_key_removed_is_still_the_vaults() {
    let setup = Setup {
        wallet: Wallet::Electrum,
        held: false,
        had: [vec![Had::Bare(0), Had::Wallet], Vec::new()],
        come: [Come::Absent; 3],
        lost: false,
        past: Past::default(),
    };
    let mut model = Model::start(&setup);
    for step in [
        Step::Begin,
        Step::Ready(0),
        NEXT,
        Step::LockOne(0),
        Step::RemoveAll,
        NEXT,
        NEXT,
    ] {
        model.step(step);
    }
    assert_eq!(done(&mut model, Item::Vault(0)), Some(false));
    assert_eq!(faults(&model), []);
}

/// Invariant: A string the plan puts in one vault, whose paper is lost and whose one copy is in another, is brought there by that vault's own **Move to** once Save into asked for it: the item is then done and the backup reaches its end.
/// Regression: Save into looks for a string among the loaded key's alone and asks for it to be typed, which nobody can whose paper is lost.
/// Owner: app
#[test]
fn a_string_whose_paper_is_lost_is_moved_from_the_other_vault() {
    let setup = Setup {
        wallet: Wallet::Codex32,
        held: false,
        had: [Vec::new(), vec![Had::Plan(Stored::StringD), Had::String(2)]],
        come: [Come::Without(2), Come::Whole, Come::Whole],
        lost: true,
        past: Past::default(),
    };
    let mut model = Model::start(&setup);
    model.step(Step::Begin);
    let string = |m: &Model, vault: &str| {
        let holds = m.holds(vault).iter();
        holds.filter(|k| matches!(k, Kept::String(_))).count()
    };
    until(&mut model, 6, |m| string(m, "home.kdbx") == 1);
    assert_eq!(string(&model, "office.kdbx"), 0, "moved, not copied");
    assert_eq!(done(&mut model, Item::Vault(0)), Some(true));
    model.finish();
    assert!(
        model.finished && model.faults.is_empty(),
        "{:?}",
        faults(&model)
    );
}

/// Invariant: Where a key of a wallet's words with another passphrase is here too, the vaults Lock and write seals say the wallet's backup is done, and it reaches its end.
/// Regression: That key was held by the mark on the wallet's own record alone, and still was at the seal after the mark had come off, so the record was marked again and the restored key signed nothing until its backup was written once more.
/// Owner: app
#[test]
fn another_passphrase_of_the_words_leaves_no_mark_on_the_vaults() {
    let mut model = Model::start(&Setup {
        wallet: Wallet::Multisig,
        held: true,
        had: [vec![Had::Seed(0), Had::Wallet], Vec::new()],
        come: [Come::Whole, Come::Whole, Come::Whole],
        lost: false,
        past: Past::default(),
    });
    for step in [Step::Begin, Step::Ready(0), Step::LoadOther(1)] {
        model.step(step);
    }
    model.finish();
    assert_eq!(faults(&model), []);
    assert!(model.finished);
}

/// Invariant: A vault locked by itself past the lock without the seed the plan puts in it is filled again by the round's Copy the key, locked and written, and the backup reaches its end.
/// Regression: Its stick was refused, and what put the seed back was a checklist that is closed past the lock.
/// Owner: app
#[test]
fn a_vault_that_lost_its_seed_past_the_lock_is_filled_by_the_round() {
    let setup = Setup {
        wallet: Wallet::Words,
        held: false,
        had: [Vec::new(), Vec::new()],
        come: [Come::Whole; 3],
        lost: false,
        past: Past::default(),
    };
    let mut model = Model::start(&setup);
    model.step(Step::Begin);
    model.step(Step::Ready(0));
    until(&mut model, 14, |m| m.look().flow.is_some());
    let seed = |m: &mut Model| {
        m.look().open.iter().enumerate().find_map(|(v, o)| {
            let key = o.holds.iter().position(|k| matches!(k, Kept::Key { .. }))?;
            Some((v as u32, o.places[key] as u32))
        })
    };
    for n in 0..4 {
        if seed(&mut model).is_none() {
            model.step(Step::Unlock(n));
        }
    }
    let (v, at) = seed(&mut model).expect("the vault with the seed");
    model.step(Step::Delete(v, at));
    model.step(Step::LockOne(v));
    let step = model.look().flow.expect("the flow").step;
    assert_eq!(step, faraday_backup_flow::Step::Vaults);
    until(&mut model, 8, |m| m.filled);
    model.finish();
    assert!(
        model.finished && model.faults.is_empty(),
        "{:?}",
        faults(&model)
    );
}

/// Back up of `wallet` by the ready plan `ready` (0 one vault, 1 two), with `more` pressed on the
/// board, taken to its flow past the lock, where the person has no key loaded and unlocks the vaults
/// asked for alone.
fn past_the_lock(wallet: Wallet, ready: u32, more: &[BoardPress]) -> Model {
    let setup = Setup {
        wallet,
        held: false,
        had: [Vec::new(), Vec::new()],
        come: [Come::Whole; 3],
        lost: false,
        past: Past {
            sparing: true,
            ..Past::default()
        },
    };
    let mut model = Model::start(&setup);
    model.step(Step::Begin);
    model.step(Step::Ready(ready));
    for &p in more {
        model.step(Step::Press(p));
    }
    until(&mut model, 24, |m| m.look().flow.is_some());
    model.step(Step::RemoveAll);
    model.trace = Some(Vec::new());
    model
}

/// Vault `v` of a ready plan, on the one stick of its place.
fn vault(v: usize) -> Zone {
    Zone::Vault(v, 0, v)
}

/// The passphrase put with the seed in the first vault.
fn passphrase_in_the_first() -> [BoardPress; 2] {
    let chip = Chip::List(Thing::Pass(0));
    [BoardPress::Menu(chip), BoardPress::MenuTo(vault(0))]
}

/// Whether each of the two vaults holds the seed's words, and the passphrase in any record.
fn words_and_passphrase(model: &Model) -> [(bool, bool); 2] {
    ["home.kdbx", "office.kdbx"].map(|name| {
        let holds = model.holds(name);
        let words = holds.iter().any(|k| matches!(k, Kept::Key { .. }));
        let with = |k: &Kept| matches!(k, Kept::Key { pass: Some(_), .. } | Kept::Pass(_));
        (words, holds.iter().any(with))
    })
}

/// The round goes on with no key loaded until its vaults are filled, and the backup to its end.
fn filled_without_a_key(model: &mut Model) -> [(bool, bool); 2] {
    until(model, 6, |m| m.filled);
    let asked = !model.look().keys.is_empty();
    assert!(!asked, "a key was asked for: {:?}", model.trace);
    let holds = words_and_passphrase(model);
    model.finish();
    let clean = model.finished && model.faults.is_empty();
    assert!(clean, "{:?}", faults(model));
    holds
}

/// Invariant: A passphrase moved past the lock from the vault of its seed to the other leaves the first with the words alone, with no key loaded, and the backup reaches its end.
/// Regression: The passphrase stayed beside its words, nothing said so, and the vault was sealed and written with both.
/// Owner: app
#[test]
fn a_passphrase_moved_past_the_lock_leaves_its_seeds_vault() {
    let mut more = passphrase_in_the_first().to_vec();
    more.push(BoardPress::Off(vault(1), Thing::Seed(0)));
    let mut model = past_the_lock(Wallet::Passphrase, 1, &more);
    model.step(Step::MoveVault(1, 0));
    let holds = filled_without_a_key(&mut model);
    assert_eq!(holds, [(true, false), (false, true)]);
}

/// Invariant: A passphrase taken off the one vault past the lock, its paper checked before it, leaves the words alone there.
/// Regression: The passphrase stayed in the vault, unnamed, though the plan drew it on paper alone.
/// Owner: app
#[test]
fn a_passphrase_on_paper_leaves_its_vault_past_the_lock() {
    let mut model = past_the_lock(Wallet::Passphrase, 0, &passphrase_in_the_first());
    model.step(Step::OffVault(1));
    let holds = filled_without_a_key(&mut model);
    assert_eq!(holds[0], (true, false));
}

/// The places the plan on the board keeps the first seed's passphrase on paper at, of how many.
fn passphrase_papers(model: &mut Model) -> (Vec<usize>, usize) {
    let answers = model.look().said.answers;
    let map = answers.map.as_deref().unwrap_or_default();
    let on = |s: &&faraday_plan::Spot| {
        let mut holds = s.holds.iter();
        holds.any(|(w, _)| *w == faraday_plan::What::Passphrase(0))
    };
    let place = |s: &faraday_plan::Spot| match s.at {
        faraday_plan::At::Place(p) => Some(p),
        _ => None,
    };
    let at = map.iter().filter(on).filter_map(place).collect();
    (at, map.iter().filter_map(place).count())
}

/// What the plan does with the paper of a passphrase whose key leaves the session before the lock.
/// The board puts a passphrase on paper only while its key is here.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Paper {
    /// Nothing: it stays the one typed back.
    Stays,
    /// Typed back, it is taken off once the key has gone; the key comes back for it to be put at
    /// another place, and goes again.
    Moves,
    /// It is new, the passphrase in the vault alone before, and the key goes before it is typed back.
    New,
}

/// A backup that puts the seed with its passphrase in one vault, and whose key is taken out of the
/// session before Lock and write, `paper` with it. Past the lock the passphrase is taken off the
/// vault, and the round goes on, its vault unlocked on the flow's card, which loads no key, until it
/// is filled, stopped or three steps on.
fn passphrase_off_its_vault(paper: Paper) -> Model {
    let setup = Setup {
        wallet: Wallet::Passphrase,
        held: false,
        had: [Vec::new(), Vec::new()],
        come: [Come::Whole; 3],
        lost: false,
        past: Past {
            sparing: true,
            ..Past::default()
        },
    };
    let mut model = Model::start(&setup);
    let pass = Thing::Pass(0);
    let press = |m: &mut Model, all: &[BoardPress]| {
        for &p in all {
            m.step(Step::Press(p));
        }
    };
    model.step(Step::Begin);
    model.step(Step::Ready(0));
    press(&mut model, &passphrase_in_the_first());
    let (at, places) = passphrase_papers(&mut model);
    let on = Zone::Paper(at[0]);
    if paper == Paper::New {
        press(&mut model, &[BoardPress::Off(on, pass)]);
    }
    until(&mut model, 8, |m| done(m, Item::Vault(0)) == Some(true));
    let item = Item::Passphrase(0);
    let listed = (paper != Paper::New).then_some(true);
    assert_eq!(done(&mut model, item), listed);
    if paper == Paper::Moves {
        model.step(Step::Remove(0));
        model.step(Step::Change);
        press(&mut model, &[BoardPress::Off(on, pass)]);
        model.step(Step::Load(0));
    }
    if paper != Paper::Stays {
        model.step(Step::Change);
        assert!(passphrase_papers(&mut model).0.is_empty(), "{paper:?}");
        let to = (0..places).find(|&p| p != at[0]).unwrap_or(at[0]);
        let to = BoardPress::MenuTo(Zone::Paper(to));
        press(&mut model, &[BoardPress::Menu(Chip::List(pass)), to]);
        assert_eq!(passphrase_papers(&mut model).0.len(), 1, "{paper:?}");
    }
    model.step(Step::Remove(0));
    assert!(model.look().keys.is_empty() && done(&mut model, item).is_none());
    until(&mut model, 24, |m| m.look().flow.is_some());
    assert_eq!(words_and_passphrase(&model)[0], (true, true));
    model.trace = Some(Vec::new());
    model.step(Step::OffVault(1));
    for _ in 0..3 {
        let stopped = |m: &mut Model| m.look().flow.is_some_and(|f| f.stopped.is_some());
        if !model.filled && !stopped(&mut model) {
            model.step(NEXT);
        }
    }
    model
}

/// Invariant: A passphrase typed back from its paper before the lock leaves its vault past it though its key was taken out of the session between: the paper is as it was.
/// Regression: The rule that watches for a last copy read the papers off the checklist at the lock, which lists no item of a key that is not here.
/// Owner: app
#[test]
fn a_checked_paper_counts_though_its_key_has_gone() {
    let mut model = passphrase_off_its_vault(Paper::Stays);
    assert_eq!(filled_without_a_key(&mut model)[0], (true, false));
}

/// Invariant: A passphrase whose paper the plan put at a new place, its key gone before anybody checked it there, stays in its vault past the lock, unlocked on the flow's card.
/// Regression: The paper of a key that had gone still counted as typed back after the plan had taken it off and put it at another place, and the passphrase left its last vault.
/// Owner: app
#[test]
fn a_paper_not_checked_as_it_is_lets_no_passphrase_go() {
    let mut went = Vec::new();
    for paper in [Paper::Moves, Paper::New] {
        let model = passphrase_off_its_vault(paper);
        if model.filled || !words_and_passphrase(&model)[0].1 || !model.faults.is_empty() {
            went.push((paper, faults(&model)));
        }
    }
    assert_eq!(went, []);
}

/// Invariant: A seed taken off one vault past the lock while the other that has it is locked: the round asks for the other vault too, and the seed leaves the first.
/// Regression: The round asked for the first vault alone, and its copy stopped at the seed, which only the person could take out.
/// Owner: app
#[test]
fn a_seed_taken_off_a_vault_waits_for_the_other_that_has_it() {
    // Without the description the first vault takes nothing the other has.
    let bare = BoardPress::Off(vault(0), Thing::Whole);
    let mut model = past_the_lock(Wallet::Words, 1, &[bare]);
    model.step(Step::Press(BoardPress::Off(vault(0), Thing::Seed(0))));
    model.step(NEXT);
    assert_eq!(model.look().open.len(), 2, "both vaults are asked for");
    let holds = filled_without_a_key(&mut model);
    assert_eq!(holds.map(|h| h.0), [false, true]);
}

/// A string the person takes off its vault past the lock, the key loaded from another set's papers
/// by then: they delete it there by hand and lock, and its stick, written before with the string, is
/// written again. Then the plan has it back.
fn a_string_deleted_by_hand() -> Model {
    let mut steps = vec![Step::MoveVault(2_451_849, 1_878_026), Step::ByHand];
    steps.extend([Step::Next(1); 5]);
    steps.push(Step::MoveBack);
    let setup = Setup {
        wallet: Wallet::Codex32,
        held: false,
        had: [
            vec![Had::Old(0), Had::Plan(Stored::Paper)],
            vec![Had::Old(0)],
        ],
        come: [Come::Whole; 3],
        lost: false,
        past: Past {
            after: 2,
            steps,
            bare: true,
            sparing: false,
        },
    };
    let steps = [
        Step::Begin,
        Step::AddVault(0),
        Step::AddVault(1_353_981_399),
        Step::Shift(16_265_393, 7_471_091),
        Step::Shift(7_445_241, 3_538_495),
        Step::Shift(5_042_736, 2_648_560),
        Step::Off(15_478_726),
        Step::Off(9_091_103),
        Step::Place(8_505_374, 10_534_152),
        Step::NoPlan,
        Step::Next(1),
        Step::Next(13_036_393),
        Step::Next(12_961_027),
        Step::Behind(11_135_923),
        Step::StickOut,
    ];
    Model::run(&setup, &steps, false)
}

/// Invariant: A string deleted by hand as the changed plan has it goes from its stick at the next write, and the seed still comes back from the vaults and the sticks: two other strings of its set are there.
/// Regression: The model counted what the vault held by the set the key was loaded from since, so it did not know the string for one the person deleted; and nothing asked whether its set still gave the seed.
/// Owner: app
#[test]
fn a_string_deleted_by_hand_leaves_a_set_that_gives_the_seed() {
    let model = a_string_deleted_by_hand();
    assert!(
        faults(&model).is_empty() && model.finished,
        "{:?}",
        faults(&model)
    );
    assert!(!model.left.is_empty(), "no last copy of a string went");
    assert!(
        model.left.iter().all(|l| l.in_vaults.len() >= 2),
        "{:?}",
        model.left
    );
}

/// A piece of the plan's text taken from one spot and put at the end of the next.
fn piece_moved(text: &str) -> String {
    let mut lines: Vec<Vec<&str>> = text.lines().map(|l| l.split(' ').collect()).collect();
    let spots: Vec<usize> = (0..lines.len())
        .filter(|&n| lines[n][0] == "spot")
        .collect();
    let two = |w: &&[usize]| lines[w[0]].len() > 3 && lines[w[0]][1] != lines[w[1]][1];
    let (from, to) = spots
        .windows(2)
        .find(two)
        .map(|w| (w[0], w[1]))
        .expect("two spots");
    let piece = lines[from].pop().expect("a piece");
    lines[to].push(piece);
    lines.iter().map(|l| l.join(" ") + "\n").collect()
}

/// The plan's text with the pieces of each spot the other way round.
fn pieces_turned(text: &str) -> String {
    let turned = |l: &str| {
        let mut parts: Vec<&str> = l.split(' ').collect();
        if parts[0] == "spot" {
            parts[2..].reverse();
        }
        parts.join(" ") + "\n"
    };
    text.lines().map(turned).collect()
}

/// Invariant: A plan with a piece taken off and put back is the plan it was: an older copy of a vault sealed under it, locked by itself, is whole on its stick. A copy of the plan that keeps a piece elsewhere is not.
/// Regression: The model compared the two plans' text, in which the piece put back comes last, and called the stick's plan an older one.
/// Owner: app
#[test]
fn a_piece_put_back_leaves_the_plan_as_it_was() {
    let setup = Setup {
        wallet: Wallet::Multisig,
        held: false,
        had: [vec![Had::Wallet], Vec::new()],
        come: [Come::Whole, Come::Without(1), Come::Whole],
        lost: false,
        past: Past {
            after: 0,
            steps: vec![
                Step::OffVault(3_701_380),
                Step::ByHand,
                Step::Next(1),
                Step::MoveBack,
            ],
            bare: true,
            sparing: true,
        },
    };
    let steps = [
        Step::Remove(9_209_498),
        Step::Off(9_745_047),
        Step::Next(14_518_670),
        Step::Next(11_386_814),
        Step::Next(11_320_008),
        Step::Next(6_621_892),
        Step::Next(6_144_195),
        Step::Change,
        Step::Off(828_151),
        Step::Next(3_137_605),
        Step::Next(13_505_661),
        Step::Off(14_128_157),
        Step::Next(3_974_335),
        Step::Ready(11_170_023),
        Step::AddVault(9_191_103),
        Step::Again(16_395_257),
        Step::Next(11_500_282),
        Step::Keeps(3_545_881),
        Step::Next(581_426),
        Step::Next(11_625_954),
        Step::Next(14_416_034),
        Step::Current(7_440_886),
        Step::LoadOther(8_618_902),
        Step::StickIn(803_397),
        Step::Next(15_604_906),
        Step::Next(4_396_841),
    ];
    let mut model = Model::run(&setup, &steps, false);
    assert!(
        faults(&model).is_empty() && model.finished,
        "{:?}",
        faults(&model)
    );
    assert_eq!(model.written_with(str::to_string), Vec::<String>::new());
    assert_eq!(model.written_with(pieces_turned), Vec::<String>::new());
    let elsewhere = model.written_with(piece_moved);
    assert_eq!(elsewhere, ["A stick is written, lacking the plan as it is"]);
}

/// The order below, the papers of the set counted or not.
fn a_seed_taken_off_its_vault(papers_count: bool) -> Model {
    let mut steps = vec![Step::RemoveAll, Step::OffVault(793_216)];
    steps.extend([Step::Next(1); 6]);
    let setup = Setup {
        wallet: Wallet::Codex32,
        held: false,
        had: [vec![Had::Old(0), Had::Old(1), Had::Old(2)], Vec::new()],
        come: [Come::Without(0), Come::Whole, Come::Absent],
        lost: false,
        past: Past {
            after: 1,
            steps,
            bare: false,
            sparing: true,
        },
    };
    let steps = [
        Step::Begin,
        Step::AddVault(3_856_958_328),
        Step::Shift(4_228_237, 8_925_078),
        Step::Shift(5_067_927, 7_156_448),
        Step::Place(15_227_688, 12_558_820),
        Step::Shift(16_104_173, 1_373_193),
        Step::Shift(16_209_184, 5_935_485),
    ];
    let mut model = Model::start(&setup);
    model.papers_count = papers_count;
    for step in steps {
        model.step(step);
    }
    model.finish();
    model
}

/// Invariant: A codex32 seed taken off its vault past the lock goes, once its key is typed back, from the vault and its stick, and comes back from its strings: two of them are in the plan's vaults, on the sticks or on paper typed back before the lock.
/// Regression: The model asked for a copy of the seed whole, and called the seed lost where its set still gave it back.
/// Owner: app
#[test]
fn a_seed_taken_off_its_vault_comes_back_from_its_strings() {
    let model = a_seed_taken_off_its_vault(true);
    assert!(
        faults(&model).is_empty() && model.finished,
        "{:?}",
        faults(&model)
    );
    assert!(!model.left.is_empty(), "no last copy of the seed went");
    for left in &model.left {
        let stick = left.on_sticks.difference(&left.papers).count();
        let paper = left.papers.difference(&left.on_sticks).count();
        assert!(stick >= 1 && paper >= 1, "{left:?}");
    }
    let without = a_seed_taken_off_its_vault(false);
    let lost = (3, "Next took the last copy of a seed".to_string());
    assert!(faults(&without).contains(&lost), "{:?}", faults(&without));
}

/// Invariant: A vault whose good copy the person locked again by hand, its string not to be told by the key loaded, is filled by the round, and the backup reaches its end.
/// Regression: The model locked the good copy again at every press and never went on with the round.
/// Owner: app
#[test]
fn a_good_copy_that_cannot_be_told_leaves_the_round() {
    let setup = Setup {
        wallet: Wallet::Codex32,
        held: true,
        had: [vec![Had::Plan(Stored::StringC)], vec![Had::Seed(0)]],
        come: [Come::Whole; 3],
        lost: false,
        past: Past {
            after: 2,
            steps: vec![
                Step::OffVault(16_142_455),
                Step::ByHand,
                Step::Next(1),
                Step::MoveBack,
            ],
            bare: true,
            sparing: true,
        },
    };
    let steps = [
        Step::Begin,
        Step::AddVault(0),
        Step::AddVault(845_853_166),
        Step::Shift(12_824_172, 10_479_749),
        Step::Shift(10_832_397, 15_216_172),
        Step::Shift(8_823_174, 8_796_382),
        Step::Apart(12_796_414),
        Step::NoPlan,
        Step::Next(1),
        Step::Older(16_410_383),
        Step::Next(7_274_192),
        Step::Next(5_745_727),
        Step::Next(6_704_127),
        Step::Next(16_646_144),
        Step::RemoveAll,
        Step::Unlock(8_283_854),
        Step::Move(9_133_993, 8_221_514),
        Step::Place(7_843_262, 15_487_377),
        Step::Shift(334_545, 8_701_560),
        Step::Next(11_837_367),
        Step::Next(16_610_055),
        Step::Next(2_929_250),
        Step::Next(8_239_670),
        Step::Next(12_801_159),
        Step::Next(5_676_836),
        Step::Older(6_092_005),
        Step::Next(2_031_287),
        Step::Next(13_257_084),
        Step::Move(1_994_679, 15_696_007),
        Step::Again(9_126_559),
        Step::StickIn(3_615_473),
        Step::Next(10_217_608),
        Step::Next(11_399_551),
        Step::StickIn(3_682_812),
        Step::Next(8_966_971),
    ];
    let model = Model::run(&setup, &steps, false);
    assert!(
        faults(&model).is_empty() && model.finished,
        "{:?}",
        faults(&model)
    );
    let did = "filled by the round after a good copy";
    assert!(model.did.contains(did), "{:?}", model.did);
}

/// Invariant: A string the person took off the plan and deleted from its vault may go from the stick too, with no two strings of its set left, while the vault's file there keeps the seed whole.
/// Regression: The model asked for two strings of the set, and called the string lost beside the seed itself.
/// Owner: app
#[test]
fn a_string_goes_from_the_vault_that_keeps_its_seed_whole() {
    let mut steps = vec![Step::OffVault(8_106_279), Step::ByHand];
    steps.extend([Step::Next(1); 4]);
    steps.push(Step::MoveBack);
    let setup = Setup {
        wallet: Wallet::Codex32,
        held: true,
        had: [
            vec![Had::Gone(0), Had::Gone(1), Had::Gone(2), Had::Old(0)],
            vec![Had::Old(0), Had::Old(1), Had::Old(2)],
        ],
        come: [Come::Whole; 3],
        lost: false,
        past: Past {
            after: 1,
            steps,
            bare: true,
            sparing: true,
        },
    };
    let steps = [
        Step::Begin,
        Step::AddVault(0),
        Step::AddVault(427_767_012),
        Step::Shift(9_430_031, 14_362_123),
        Step::Shift(10_210_551, 1_301_308),
        Step::AddVault(16_285_682),
        Step::Place(14_411_780, 3_297_184),
        Step::NoPlan,
        Step::DropVault(13_085_592),
        Step::Next(1_061_696),
        Step::Next(16_215_321),
        Step::Next(2_630_597),
        Step::Off(11_714_500),
        Step::Change,
        Step::Next(15_152_190),
        Step::Next(16_693_738),
        Step::Next(1_947_363),
        Step::Next(5_494_068),
    ];
    let model = Model::run(&setup, &steps, false);
    assert!(
        faults(&model).is_empty() && model.finished,
        "{:?}",
        faults(&model)
    );
    let left = model.left.last().expect("no last copy of a string went");
    assert!(left.whole.1 && left.in_vaults.len() < 2, "{left:?}");
}

/// Invariant: What a backup locked before its end put in a vault was there before the next one is begun: the next one's plan, a passphrase moved to another vault and back, leaves it there, and the stick is written.
/// Regression: The model took what the first backup had saved for the second's own, and called the stick's seed one its plan took out.
/// Owner: app
#[test]
fn what_an_unfinished_backup_left_was_there_before_the_next() {
    let setup = Setup {
        wallet: Wallet::Multisig,
        held: false,
        had: [vec![Had::Wallet], Vec::new()],
        come: [Come::Without(0), Come::Seed, Come::Seed],
        lost: false,
        past: Past {
            after: 1,
            steps: vec![
                Step::MoveVault(11_657_642, 2_611_515),
                Step::ByHand,
                Step::Next(1),
                Step::MoveBack,
            ],
            bare: true,
            sparing: true,
        },
    };
    let steps = [
        Step::Begin,
        Step::Ready(1),
        Step::Place(14_300_413, 13_869_528),
        Step::Next(1),
        Step::Next(2_853_710),
        Step::Next(12_381_813),
        Step::Next(8_534_993),
        Step::Next(13_510_487),
        Step::Next(3_474_413),
        Step::Next(14_912_523),
        Step::Lock,
    ];
    let model = Model::run(&setup, &steps, false);
    assert!(
        faults(&model).is_empty() && model.finished,
        "{:?}",
        faults(&model)
    );
}
