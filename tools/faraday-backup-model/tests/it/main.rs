//! The backup model test: Back up, the wallet's backup flow, the vault owner and the session driven
//! together in orders of ordinary steps, and what they say held against what the vaults and the
//! sticks hold, read by the test itself.

mod look;
mod machine;
mod model;
mod orders;
mod plan;
mod read;
mod root;
mod steps;
mod truth;

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use faraday_backup::board::{BoardPress, Ready};
use faraday_backup::{Msg as BackMsg, Own};
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::KeyInput;
use faraday_kernel::{FlowMsg, WalletId};
use faraday_plan::Item;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_wallets_area::Msg as AreaMsg;

use machine::Machine;
use model::{Model, Setup};
use root::Do;
use steps::{Draw, Past, Step};

/// The run of `seed`: how it begins and its steps.
fn drawn(seed: u64) -> (Setup, Vec<Step>) {
    let mut d = Draw(seed);
    let mut setup = Setup::drawn(&mut d);
    setup.past = Past::drawn(seed);
    // A plan is made first, most often moved about by hand; then anything.
    let mut steps = vec![Step::Begin];
    if setup.wallet.has_strings() && d.below(4) > 0 {
        // Its strings are on the paper of a new plan; a ready plan has its words in their place.
        steps.extend([Step::AddVault(0), Step::AddVault(d.next())]);
        steps.extend((0..2).map(|_| Step::Shift(d.next() >> 8, d.next() >> 8)));
    } else {
        steps.push(Step::Ready(d.below(2)));
    }
    steps.extend((0..d.below(7)).map(|_| d.on_the_board()));
    if setup.past.bare {
        steps.push(Step::NoPlan);
    }
    steps.push(Step::Next(1));
    let n = 4 + d.below(26);
    steps.extend((0..n).map(|_| d.step()));
    (setup, steps)
}

/// Invariant: The two sets the model gives a codex32 seed have the same headers and other strings.
/// Regression: Two splits drew two identifiers, so no run met an old string that reads like the new one.
/// Owner: app
#[test]
fn the_models_old_set_reads_like_the_new_one() {
    let truth = truth::Truth::new(truth::Wallet::Codex32);
    assert!(truth.sets_share_a_header(), "{:?}", truth.seeds);
}

/// The fewest of `steps` that still break rule `rule` with `what`.
fn fewest(setup: &Setup, steps: &[Step], rule: u8, what: &str) -> Vec<Step> {
    let breaks = |steps: &[Step]| {
        let model = Model::run(setup, steps, false);
        model
            .faults
            .iter()
            .any(|f| f.rule == rule && f.what == what)
    };
    let mut steps = steps.to_vec();
    let mut size = steps.len().div_ceil(2).max(1);
    loop {
        let mut at = 0;
        while at < steps.len() {
            let mut fewer = steps.clone();
            fewer.drain(at..(at + size).min(steps.len()));
            if breaks(&fewer) {
                steps = fewer;
            } else {
                at += size;
            }
        }
        if size == 1 {
            return steps;
        }
        size = size.div_ceil(2);
    }
}

/// A number from the environment, or `or`.
fn asked(name: &str, or: u64) -> u64 {
    let v = std::env::var(name).ok();
    v.and_then(|v| v.parse().ok()).unwrap_or(or)
}

/// What a number of runs came to.
#[derive(Default)]
struct Sum {
    runs: u64,
    steps: u64,
    finished: u64,
    /// How many loaded the key from the other bundle past the lock, a vault with a string locked.
    other_past: u64,
    /// How many filled a vault by the round's Copy the key.
    filled: u64,
    /// How many did each thing past the lock (`Model::did`).
    did: BTreeMap<&'static str, u64>,
    /// The items the model has no presses for, and how many runs met each.
    beyond: BTreeMap<String, u64>,
    /// Each rule broken, how, the first seed that did and how many did.
    found: BTreeMap<(u8, String), (u64, u64)>,
}

/// The seeds `next` gives until `until`, each run whole.
fn runs(next: &AtomicU64, last: u64, until: Instant, sum: &Mutex<Sum>) {
    loop {
        let seed = next.fetch_add(1, Ordering::Relaxed);
        if seed >= last || Instant::now() > until {
            return;
        }
        let (setup, steps) = drawn(seed);
        let run = std::panic::catch_unwind(|| Model::run(&setup, &steps, false));
        let mut sum = sum
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        sum.runs += 1;
        let mut faults = Vec::new();
        match run {
            Ok(model) => {
                sum.steps += model.steps as u64;
                sum.finished += u64::from(model.finished);
                sum.other_past += u64::from(model.other_past);
                sum.filled += u64::from(model.filled);
                for what in model.did {
                    *sum.did.entry(what).or_default() += 1;
                }
                for b in model.beyond {
                    *sum.beyond.entry(b).or_default() += 1;
                }
                faults.extend(model.faults.into_iter().map(|f| (f.rule, f.what)));
            }
            Err(_) => faults.push((0, "a panic".to_string())),
        }
        for f in faults {
            let seen = sum.found.entry(f).or_insert((seed, 0));
            seen.0 = seen.0.min(seed);
            seen.1 += 1;
        }
    }
}

/// The runs the push's check makes, beside the orders of `orders.rs`. Each was seen to fail with
/// the faults it is here for put back: a string or a passphrase told by its name alone, and an item
/// done without asking (7); a vault's want lost with a key removed (22); a key let go before its
/// string or passphrase is on a stick, and a vault locked by itself just before Lock and write
/// (24); what another vault is to hold (113).
const FIXED: [u64; 4] = [7, 22, 24, 113];

/// Invariant: In each of a few orders of ordinary steps (a key removed, a vault locked, the plan changed, an older copy opened) no backup says it is done, sealed or written without what its plan puts there, none lets a key go early, deletes the last copy of a secret or keeps one where the plan does not, and each reaches its end.
/// Regression: Three reviews each found orders nobody had thought of: a save that deleted a key held nowhere else, a stick written with an old set's string, a vault with another vault's seed.
/// Owner: app
#[test]
fn a_backup_holds_in_the_fixed_orders_of_steps() {
    std::thread::scope(|s| {
        let run = |seed| {
            s.spawn(move || {
                let (setup, steps) = drawn(seed);
                let model = Model::run(&setup, &steps, false);
                let faults = model.faults.iter().map(|f| (f.rule, f.at, f.what.clone()));
                (seed, faults.collect::<Vec<_>>(), model.finished)
            })
        };
        for run in FIXED.map(run) {
            let (seed, faults, finished) = run.join().expect("a run without a panic");
            assert!(faults.is_empty() && finished, "seed {seed}: {faults:?}");
        }
    });
}

/// Invariant: As [`a_backup_holds_in_the_fixed_orders_of_steps`], in every order drawn while it runs.
/// Regression: The orders that broke a backup were ones nobody had thought of, so a fixed set finds only the ones known.
/// Owner: app
///
/// By hand: `BACKUP_MODEL_SECS` seconds of runs, or `BACKUP_MODEL_RUNS` of them, from seed
/// `BACKUP_MODEL_FROM`, on `BACKUP_MODEL_THREADS` threads. Each rule broken is printed once, with its
/// first seed; with `BACKUP_MODEL_FEWEST` set, with the fewest steps that break it and what each did.
#[test]
#[ignore = "drawn runs for as long as asked, by hand: just backup-model"]
fn long() {
    if std::env::var("BACKUP_MODEL_TRACE").is_ok() {
        let (setup, steps) = drawn(asked("BACKUP_MODEL_TRACE", 0));
        let model = Model::run(&setup, &steps, true);
        let trace = model.trace.unwrap_or_default().join("\n  ");
        println!("{setup:?}\n  {trace}");
        for f in model.faults {
            println!("RULE {} after step {}: {}", f.rule, f.at, f.what);
        }
        return;
    }
    let from = asked("BACKUP_MODEL_FROM", 0);
    let last = from.saturating_add(asked("BACKUP_MODEL_RUNS", u64::from(u32::MAX)));
    let begun = Instant::now();
    let until = begun + Duration::from_secs(asked("BACKUP_MODEL_SECS", 60));
    let (next, sum) = (AtomicU64::new(from), Mutex::new(Sum::default()));
    std::thread::scope(|s| {
        for _ in 0..asked("BACKUP_MODEL_THREADS", 4) {
            s.spawn(|| runs(&next, last, until, &sum));
        }
    });
    let sum = sum
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    println!(
        "{} runs, {} steps, {} to their end, {} with the other bundle past the lock, {} filled by the round, past the lock {:?}, beyond {:?}, {:?}",
        sum.runs,
        sum.steps,
        sum.finished,
        sum.other_past,
        sum.filled,
        sum.did,
        sum.beyond,
        begun.elapsed()
    );
    for ((rule, what), (seed, n)) in &sum.found {
        println!("RULE {rule} seed {seed} in {n} runs: {what}");
    }
    if std::env::var("BACKUP_MODEL_FEWEST").is_ok() {
        std::thread::scope(|s| {
            for ((rule, what), (seed, _)) in &sum.found {
                s.spawn(move || {
                    let (setup, steps) = drawn(*seed);
                    let steps = fewest(&setup, &steps, *rule, what);
                    let model = Model::run(&setup, &steps, true);
                    let trace = model.trace.unwrap_or_default().join("\n  ");
                    println!("\nRULE {rule} {what}\n{setup:?}\n{steps:?}\n  {trace}");
                });
            }
        });
    }
    assert!(sum.found.is_empty(), "rules broken: {}", sum.found.len());
}

fn back(own: Own) -> AreaMsg {
    AreaMsg::Backup(FlowMsg::Own(own))
}

/// Invariant: A key made here, planned on paper and in a vault, saved, locked and written is on the stick, and the test's own reader finds it there.
/// Regression: The model drove no step of a backup to its end, so a rule it held was never asked.
/// Owner: app
#[test]
fn a_backup_goes_from_its_plan_to_its_stick() {
    let home = faraday_testkit::empty_vault("Home", 0x31).expect("a vault");
    let mut m = Machine::start(&[("home.kdbx", home)], &["one", "two"]);
    let kit = faraday_testkit::kits()
        .into_iter()
        .find(|k| k.name == "Spending")
        .expect("a kit");
    let seed = faraday_testkit::test_seeds()[0];
    m.act(Do::AddKey(
        KeyInput::Words(SecretText::of(seed.words)),
        None,
    ));
    let key = m.look().keys[0].id;
    m.act(Do::Hold(key));
    let policy = WalletPolicy::parse_any(faraday_app_test::test_compute(), &kit.descriptor);
    m.act(Do::AddWallet(
        Box::new(policy.expect("a wallet")),
        Text::of("W"),
    ));
    let t = std::time::Instant::now();
    m.unlock("home.kdbx");
    println!("unlock {:?}", t.elapsed());
    let look = m.look();
    println!(
        "keys {:?} wallets {:?} open {} {}",
        look.keys.len(),
        look.wallets,
        look.open.len(),
        kit.name
    );
    println!("told {:?}", root::take_told());
    let wallet: WalletId = look.wallets[0].0;
    m.area(back(Own::Begin {
        wallet,
        from: faraday_backup::From::Wallet,
    }));
    m.area(back(Own::Board(BoardPress::Plan(Ready::PaperAndVault))));
    m.area(back(Own::Checklist));
    let show = |m: &mut Machine, at: &str| {
        let l = m.look();
        println!(
            "{at}: rows {:?} open {:?} keys {:?} vaults {:?} told {:?} flow {:?}",
            l.said.rows,
            l.said.open,
            l.keys.len(),
            l.open.iter().map(|o| &o.holds).collect::<Vec<_>>(),
            root::take_told(),
            l.flow.map(|f| (f.step, f.sticks, f.held, f.lacks))
        );
    };
    show(&mut m, "checklist");
    for _ in 0..12 {
        let l = m.look();
        let Some(&(item, _)) = l.said.rows.iter().find(|r| !r.1) else {
            break;
        };
        m.area(back(Own::Open(item)));
        match item {
            Item::Copy(i) => m.area(back(Own::Copied { seed: i })),
            _ => m.area(AreaMsg::Backup(BackMsg::Forward)),
        }
        let t = std::time::Instant::now();
        if !m.ended() {
            show(&mut m, &format!("{item:?}"));
        }
        if m.ended() {
            println!("locked");
            m.next_process();
            println!("process {:?}", t.elapsed());
            show(&mut m, "after");
            m.area(AreaMsg::Show(faraday_wallets_area::Page::BackupFlow));
            m.stick(0, true);
            show(&mut m, "stick in");
            m.area(AreaMsg::BackupFlow(FlowMsg::Forward));
            show(&mut m, "stick taken");
            m.stick(0, false);
            m.stick(1, true);
            m.area(AreaMsg::BackupFlow(FlowMsg::Forward));
            show(&mut m, "stick two");
            m.stick(1, false);
            m.area(AreaMsg::BackupFlow(FlowMsg::Forward));
            show(&mut m, "stick end");
            break;
        }
    }
    let held = |words: &str| {
        let files = m.sticks.iter().flat_map(|s| s.1.values());
        let mut vaults = files.filter_map(|b| read::file(b));
        vaults.any(|(_, holds)| {
            let is =
                |k: &read::Kept| matches!(k, read::Kept::Key { words: Some(w), .. } if w == words);
            holds.iter().any(is)
        })
    };
    assert!(held(seed.words));
}
