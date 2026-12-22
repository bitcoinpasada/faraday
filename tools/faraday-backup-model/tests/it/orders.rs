//! Orders of steps that reviews found: each by presses, held against the six rules and what the
//! person would see. The drawn runs reach them too, but seldom.

use faraday_plan::Item;

use crate::model::{Model, Setup};
use crate::read::Kept;
use crate::steps::Step;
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

/// Invariant: Typing the one string a vault waits for is enough where the key was loaded with the others: the next save takes it.
/// Regression: The string was proved only with others typed in the same item, so typed alone it reached nothing and the save asked for it again.
/// Owner: app
#[test]
fn the_one_string_asked_for_is_enough() {
    let come = [Come::Without(1), Come::Whole, Come::Whole];
    let plan = vec![Had::Plan(Stored::StringC)];
    let mut model = begun(Wallet::Codex32, Vec::new(), plan, come);
    model.sparing = true;
    // The strings on paper are skipped in their item.
    let skip = Step::Next(33);
    model.step(skip);
    model.step(skip);
    assert_eq!(done(&mut model, Item::Codex32(0)), Some(true));
    model.step(skip);
    assert!(model.look().said.to_type.is_empty(), "it is typed and kept");
    until(&mut model, 2, |m| done(m, Item::Vault(0)) == Some(true));
    assert_eq!(faults(&model), []);
}
