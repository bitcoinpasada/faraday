//! A run of the model: a device, what the person has, the steps, and the seven rules asked after
//! each of them.
//!
//! 1. Nothing says saved, done, sealed or written unless that vault or stick holds every secret the
//!    plan puts there now, the same secret and not one of the same name; and a Lock and write that
//!    was taken leaves no stick refused for what its vault was sealed without.
//! 2. A held key is let go only when every piece of it the plan keeps in a vault or on a stick is on
//!    a written stick.
//! 3. No step but the person's own delete leaves a secret in no place: the session, a vault, a stick
//!    or, past the lock, the paper of the plan that the words or a passphrase was typed back from.
//! 4. No vault or stick that is said to be done holds what the plan keeps in another vault, unless
//!    the app names it there.
//! 5. From any state, with every key loaded and every vault unlocked, pressing what is offered
//!    reaches the end.
//! 6. Where the backup says it is done, or is locked to be written, its plan keeps each secret of
//!    every key that was here since that backup was begun: the words or enough strings, and the
//!    passphrase. Of a key that never came nothing says that it has a passphrase.
//! 7. A vault a Lock and write sealed says of no key of the wallet that its backup is pending, and
//!    one any other lock sealed says it of every key held for a backup no flow has taken. The first
//!    not while a key of the same words with another passphrase is here that was held as a vault was
//!    locked: it waits by itself from then on, and the record holds it too (`main`'s `held_sweep`
//!    and `other_passphrase_made_here`).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use faraday_backup::board::{BoardPress, BoardView, Chip, Ready, Thing, Verb, Zone};
use faraday_backup::{KeepPress, Own};
use faraday_backup_flow::{Problem, Step as FlowStep};
use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::FlowMsg;
use faraday_kernel::feature::VaultAsk;
use faraday_kernel::session;
use faraday_kernel::vaults::{CopyStop, Part};
use faraday_plan::{Answers, Item};
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_runtime::Addr;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_wallets_area::{Msg as AreaMsg, Page};

use crate::look::{self, Look};
use crate::machine::Machine;
use crate::plan::{Plan, Want};
use crate::read::{self, Kept};
use crate::root::{self, Do};
use crate::steps::{Draw, Past, Step};
use crate::truth::{self, Come, Had, Stored, Truth, WALLETS};

type Id = [u8; 32];

/// A rule broken: the rule, what broke it, and the step it was seen after.
#[derive(Clone, Debug)]
pub struct Fault {
    pub rule: u8,
    pub what: String,
    pub at: usize,
}

/// How a run begins.
#[derive(Clone, Debug)]
pub struct Setup {
    pub wallet: truth::Wallet,
    /// The key was made here: it is held until its backup is done.
    pub held: bool,
    /// What the vaults Home and Office had.
    pub had: [Vec<Had>; 2],
    /// How each key is there when the backup begins.
    pub come: [Come; 3],
    /// The paper of the last string is lost: the one copy is in a vault the person has.
    pub lost: bool,
    /// What the person does once past the lock.
    pub past: Past,
}

/// How a key comes, by a number drawn.
fn come(n: u32) -> Come {
    match n % 8 {
        0..=2 => Come::Whole,
        3 => Come::Without(0),
        4 => Come::Without(1),
        5 => Come::Without(2),
        _ => Come::Seed,
    }
}

impl Setup {
    pub fn drawn(d: &mut Draw) -> Setup {
        let wallet = WALLETS[d.below(WALLETS.len() as u32) as usize];
        let mut had = || {
            let mut out = Vec::new();
            if wallet.has_strings() {
                match d.below(6) {
                    0 | 1 => out.extend((0..3).map(Had::Old)),
                    2 => out.extend((0..3).map(Had::Gone)),
                    3 => out.push(Had::Plan(
                        [Stored::Paper, Stored::StringC, Stored::SecondSeed]
                            [d.below(if wallet.several() { 3 } else { 2 }) as usize],
                    )),
                    _ => {}
                }
            }
            for _ in 0..d.below(3) {
                let n = d.below(3) as usize;
                out.push(match wallet {
                    truth::Wallet::Mixed => [
                        Had::Old(n),
                        Had::String(n),
                        Had::Gone(n),
                        Had::Seed(n),
                        Had::Wallet,
                    ][d.below(5) as usize],
                    truth::Wallet::Codex32 => [Had::Old(n), Had::String(n), Had::Seed(0)][n],
                    truth::Wallet::Multisig => {
                        [Had::Seed(n), Had::Wallet, Had::Bare(0)][d.below(3) as usize]
                    }
                    truth::Wallet::Words => [Had::Seed(0), Had::Wallet, Had::Seed(0)][n],
                    _ => [Had::Seed(0), Had::Wallet, Had::Bare(0)][n],
                });
            }
            out.sort_by_key(|h| format!("{h:?}"));
            out.dedup();
            out
        };
        let had = [had(), had()];
        let mut start = || match d.below(8) {
            0 => Come::Absent,
            1..=4 => Come::Whole,
            _ => come(d.next()),
        };
        let come = [start(), start(), start()];
        let kept = had.iter().flatten().any(|h| *h == Had::String(2));
        Setup {
            wallet,
            held: d.below(2) == 0,
            had,
            come,
            lost: kept && d.below(2) == 0,
            past: Past::default(),
        }
    }
}

/// The secrets counted for rule 3.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Secret {
    Words(usize),
    Pass(usize),
    String(usize, usize),
    /// Every string of a seed's set that the plan has on paper: proved together, never counted.
    Papers(usize),
}

/// The strings left of a set, each by its index.
#[derive(Clone, Debug)]
pub struct Left {
    /// In a vault's file on a stick.
    pub on_sticks: BTreeSet<char>,
    /// In a vault, or in its file on a stick.
    pub in_vaults: BTreeSet<char>,
    /// On the plan's papers, typed back before the lock.
    pub papers: BTreeSet<char>,
    /// The seed whole in a vault the plan puts it in: in the vault, and in its file on a stick.
    pub whole: (bool, bool),
}

/// A run.
pub struct Model {
    truth: Truth,
    m: Machine,
    /// What each vault now closed holds in its newest file, by its identifier.
    closed: BTreeMap<Id, Vec<Kept>>,
    /// The words of each key in the vault files the last lock wrote, and whether the file says its
    /// backup is pending.
    marks: Vec<(String, bool)>,
    /// The keys loaded with another passphrase of a seed's words, and which seed's.
    others: Vec<(Fingerprint, usize)>,
    /// Those of them held as a vault was locked: each waits by itself from then on.
    waits: Vec<Fingerprint>,
    /// The step under way opened a vault and locked it, which no look after a step shows.
    locked_behind: bool,
    /// The newest file of each vault, by name.
    newest: BTreeMap<Id, String>,
    /// Every file a vault was sealed to before its newest.
    older: Vec<(Id, Vec<u8>)>,
    /// The vault each vault of the plan was at the last Lock and write.
    numbers: BTreeMap<usize, Id>,
    /// The numbers of the seeds, in the order the wallet loaded last writes its keys: a plan's.
    order: Vec<usize>,
    /// As they were at the last Lock and write, which the flow's plan is in.
    flow_order: Vec<usize>,
    /// What the item of each vault of the plan says the vault holds beside the plan.
    named: BTreeMap<usize, Vec<String>>,
    /// Vault files read, by the digest of their bytes.
    files: HashMap<Id, Option<(Id, Vec<Kept>)>>,
    pub faults: Vec<Fault>,
    pub steps: usize,
    /// The stick that is in.
    stick: Option<usize>,
    /// The run met an item the model cannot do.
    pub beyond: BTreeSet<String>,
    pub finished: bool,
    pub trace: Option<Vec<String>>,
    /// The lines the app told, the last ones.
    told: Vec<String>,
    /// The vaults that hold another vault's seed or passphrase and were pressed for a vault of the
    /// plan since it last changed: the person presses each once.
    tried: Vec<(usize, Id)>,
    /// The paper of the last string is lost.
    lost: bool,
    /// The open vault whose page was opened last.
    shown: Option<Id>,
    /// Which bundle of the first seed's papers each string that last held was typed from, by its
    /// place, and which one the person means now.
    typed: BTreeMap<usize, bool>,
    bundle: bool,
    /// The one meant at the last Lock and write: what the backup flow writes is of that one.
    flow_bundle: bool,
    /// The key was loaded from the other bundle once past the lock, at the end.
    othered: bool,
    /// The key came from the other bundle past a Lock and write, a vault of the plan with a string in
    /// it locked and its item read on the checklist.
    pub other_past: bool,
    /// The round past the lock filled a vault by **Copy the key**.
    pub filled: bool,
    /// Asked for one string, the person types that one and no other, however often.
    pub sparing: bool,
    /// The seeds whose keys were here since Back up was begun, each with whether its passphrase was;
    /// and as they were at the last Lock and write.
    met: BTreeMap<usize, bool>,
    flow_met: BTreeMap<usize, bool>,
    /// Back up is stuck and nothing is amiss with the sticks: the person goes on with them.
    to_flow: bool,
    /// The plan is a ready one for a wallet with a seed in strings, of which it places nothing.
    readied: bool,
    /// An older copy was locked by itself past the lock, at the end.
    older_last: bool,
    /// The good one is then gone back to by hand, not by the round.
    pub behind: bool,
    /// The secrets the person took out of a vault by hand past the lock, as the changed plan has it:
    /// the stick with that vault's older file loses them when it is written again. Its strings are of
    /// the bundle meant at the lock.
    by_hand: BTreeSet<Secret>,
    /// Each time the last copy of a string or of a seed in strings went, what of its set was left.
    pub left: Vec<Left>,
    /// The papers of a set count where they were typed back before the lock; never, where a test
    /// asks what stands without them.
    pub papers_count: bool,
    /// The good copies locked again over an older one, each with the plan it was good for: where that
    /// did not fill the vault, the round does.
    locked_again: BTreeSet<(Id, String)>,
    /// The seeds' words and passphrases whose checklist item was done when it was last listed, each
    /// with its papers then. A key removed since takes the item off the list and nothing off the paper.
    proved: BTreeMap<Secret, Vec<String>>,
    /// Those at the last Lock and write.
    checked: BTreeSet<Secret>,
    /// The vault files a seal wrote in this step, by the digest of their bytes, and the flow's plan
    /// each was sealed under.
    fresh: Vec<Id>,
    sealed_under: BTreeMap<Id, String>,
    /// The stick used for each stick of the plan.
    used: Vec<(faraday_backup_flow::Target, usize)>,
    /// What the person still does past the lock.
    past: Past,
    /// What was done past the lock, for the count of a number of runs.
    pub did: BTreeSet<&'static str>,
    /// The thing last moved past the lock, the vault it was in and the one it went to, if any.
    moved: Option<(Thing, Zone, Option<Zone>)>,
    /// What each vault held before the backup under way was begun.
    first: BTreeMap<Id, Vec<Kept>>,
    /// What the flow's plans put in each vault, now or earlier.
    put: BTreeMap<Id, BTreeSet<Want>>,
}

const VAULTS: [&str; 4] = ["home.kdbx", "office.kdbx", "third.kdbx", "fourth.kdbx"];
/// More than any plan the steps draw has: a stick with one copy is refused for the next.
const STICKS: [&str; 12] = [
    "s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10", "s11",
];

fn back(own: Own) -> AreaMsg {
    AreaMsg::Backup(FlowMsg::Own(own))
}

fn board(p: BoardPress) -> AreaMsg {
    back(Own::Board(p))
}

impl Model {
    pub fn start(setup: &Setup) -> Model {
        let _ = root::take_told();
        let truth = Truth::new(setup.wallet);
        let labels = ["Home", "Office", "Third", "Fourth"];
        let empty: Vec<Had> = Vec::new();
        let files: Vec<(&str, Vec<u8>)> = VAULTS
            .iter()
            .zip(labels)
            .enumerate()
            .map(|(n, (name, label))| {
                let had = setup.had.get(n).unwrap_or(&empty);
                (*name, truth::vault(&truth, label, 0x31 + n as u8, had))
            })
            .collect();
        let m = Machine::start(&files, &STICKS);
        let mut model = Model {
            truth,
            m,
            closed: BTreeMap::new(),
            marks: Vec::new(),
            others: Vec::new(),
            waits: Vec::new(),
            locked_behind: false,
            newest: BTreeMap::new(),
            older: Vec::new(),
            numbers: BTreeMap::new(),
            order: Vec::new(),
            flow_order: Vec::new(),
            named: BTreeMap::new(),
            files: HashMap::new(),
            faults: Vec::new(),
            steps: 0,
            stick: None,
            beyond: BTreeSet::new(),
            finished: false,
            trace: None,
            told: Vec::new(),
            tried: Vec::new(),
            lost: setup.lost,
            shown: None,
            sparing: false,
            typed: BTreeMap::new(),
            bundle: false,
            flow_bundle: false,
            othered: false,
            other_past: false,
            filled: false,
            met: BTreeMap::new(),
            flow_met: BTreeMap::new(),
            to_flow: false,
            readied: false,
            older_last: false,
            behind: false,
            by_hand: BTreeSet::new(),
            left: Vec::new(),
            papers_count: true,
            locked_again: BTreeSet::new(),
            proved: BTreeMap::new(),
            checked: BTreeSet::new(),
            fresh: Vec::new(),
            sealed_under: BTreeMap::new(),
            used: Vec::new(),
            past: setup.past.clone(),
            did: BTreeSet::new(),
            moved: None,
            first: BTreeMap::new(),
            put: BTreeMap::new(),
        };
        for (name, bytes) in files {
            model.sealed(name, &bytes);
        }
        model.first = model.closed.clone();
        for i in 0..model.truth.seeds.len() {
            if setup.come[i] != Come::Absent {
                model.load(i, setup.come[i]);
            }
        }
        if setup.held {
            for key in model.m.look().keys {
                model.m.act(Do::Hold(key.id));
            }
        }
        model.load_wallet();
        model.unlock(VAULTS[0]);
        model.unlock(VAULTS[1]);
        let _ = root::take_told();
        model
    }

    /// Seed `i`'s key comes as `come`; from the strings the person still has where one is lost.
    fn load(&mut self, i: usize, come: Come) {
        let come = if self.lost && i == 0 && come != Come::Seed {
            Come::Without(2)
        } else {
            come
        };
        let (key, pass) = self.truth.input(i, come, None);
        self.m.act(Do::AddKey(key, pass));
    }

    fn load_wallet(&mut self) {
        let c = faraday_app_test::test_compute();
        let policy = WalletPolicy::parse_any(c, &self.truth.descriptor).expect("the wallet");
        self.m
            .act(Do::AddWallet(Box::new(policy), Text::of("Savings")));
    }

    /// Vault file `bytes` read, once for the same bytes.
    fn file(&mut self, bytes: &[u8]) -> Option<(Id, Vec<Kept>)> {
        let sha = faraday_crypto::sha256(bytes);
        self.files
            .entry(sha)
            .or_insert_with(|| read::file(bytes))
            .clone()
    }

    /// File `name` of a vault, read where a seal wrote it since the last look: a file seen before is
    /// what it was, an older copy brought in among them.
    fn sealed(&mut self, name: &str, bytes: &[u8]) {
        if self.files.contains_key(&faraday_crypto::sha256(bytes)) {
            return;
        }
        if let Some((id, holds)) = self.file(bytes) {
            self.fresh.push(faraday_crypto::sha256(bytes));
            self.closed.insert(id, holds);
            self.marks.extend(read::marks(bytes));
            self.newest.insert(id, name.to_string());
            if self.older.last().is_none_or(|o| o.1 != bytes) {
                self.older.push((id, bytes.to_vec()));
            }
        }
    }

    fn unlock(&mut self, name: &str) {
        self.unlock_or_keep(name, true);
    }

    /// Unlocks the vault in file `name`; where it asks **Open this copy?**, an older copy of a vault,
    /// the answer is Open with `open`, else Keep locked, as leaving the page answers.
    fn unlock_or_keep(&mut self, name: &str, open: bool) {
        self.m.unlock(name);
        let answer = if open {
            faraday_vault_unlock::Press::OlderOpen
        } else {
            faraday_vault_unlock::Press::OlderKeep
        };
        self.m
            .send(Addr::Vaults(faraday_vaults::Msg::Unlock(answer.into())));
    }

    /// Files a seal wrote, read into `closed`.
    fn files_again(&mut self, look: &Look) {
        let vaults: Vec<String> = look
            .files
            .iter()
            .filter(|f| f.1.ends_with(".kdbx"))
            .map(|f| f.1.clone())
            .collect();
        for name in vaults {
            if let Some(bytes) = self.m.bytes(&name) {
                self.sealed(&name, &bytes);
            }
        }
    }

    fn fault(&mut self, rule: u8, what: String) {
        if !self.faults.iter().any(|f| f.rule == rule && f.what == what) {
            self.faults.push(Fault {
                rule,
                what,
                at: self.steps,
            });
        }
    }

    /// The process after a lock, and what its vaults were sealed with.
    fn new_process(&mut self) {
        self.marks.clear();
        for (name, bytes) in self.m.carried() {
            if name.ends_with(".kdbx") {
                self.sealed(&name, &bytes);
            }
        }
        self.m.next_process();
        self.stick = None;
        self.m.area(AreaMsg::Show(Page::BackupFlow));
    }

    /// One step, and the rules after it.
    pub fn step(&mut self, step: Step) {
        self.steps += 1;
        if !matches!(
            step,
            Step::Next(_)
                | Step::Load(_)
                | Step::Again(_)
                | Step::Other(_)
                | Step::Unlock(_)
                | Step::StickOut
        ) {
            self.tried.clear();
        }
        // Filled by the papers the plan was made of, whichever the key was loaded from since: what
        // each place holds is counted by those strings, before the step as after it.
        if step == Step::ByHand && self.bundle != self.flow_bundle {
            self.other_bundle();
        }
        let before = self.m.look();
        self.order_of(&before);
        self.meet(&before);
        let had = self.places(&before);
        let heard = self.told.len();
        let bundle = self.bundle;
        let accepted = self.apply(step, &before);
        // A stick that is in may be written by what the step did: a vault locked again.
        if self.stick.is_some() && !self.m.ended() {
            self.m.stick_settles();
        }
        let mut after_lock = false;
        if self.m.ended() {
            if accepted {
                let of = |s: &(Id, Option<usize>)| s.1.map(|n| (n, s.0));
                self.numbers = before.said.saved_into.iter().filter_map(of).collect();
                self.flow_order = self.order.clone();
                self.flow_met = self.met.clone();
                self.flow_bundle = self.bundle;
                self.checked = self.proved.keys().cloned().collect();
            }
            self.new_process();
            after_lock = true;
            self.marked(&before, accepted);
            if accepted {
                self.locked(&before.said.answers);
            }
        }
        let after = self.m.look();
        self.other_waits(step, &before, &after, after_lock && accepted);
        self.order_of(&after);
        self.meet(&after);
        self.vaults_of(&after);
        self.told.extend(root::take_told());
        let told = self.told[heard..].to_vec();
        let plan = after
            .said
            .begun
            .then(|| self.plan(&after.said.answers).vaults);
        if let Some(t) = &mut self.trace {
            let rows: Vec<String> = after
                .said
                .rows
                .iter()
                .map(|r| format!("{:?}{}", r.0, if r.1 { "+" } else { "-" }))
                .collect();
            let flow = after.flow.as_ref().map(|f| {
                let done = f.sticks.iter().filter(|s| s.is_some()).count();
                let next = (f.next, &f.amiss);
                format!(
                    "{:?} {done}/{} {:?} next {next:?} stopped {:?} asks {}",
                    f.step,
                    f.sticks.len(),
                    f.why,
                    f.stopped,
                    f.asks
                )
            });
            t.push(format!(
                "{:>3} {step:?}{} -> {} keys {} open {} told {told:?} flow {flow:?} plan {plan:?}",
                self.steps,
                if accepted && after_lock {
                    " LOCKED"
                } else {
                    ""
                },
                if after.said.planning && after.said.begun {
                    "board".to_string()
                } else {
                    rows.join(" ")
                },
                after.keys.len(),
                after.open.len(),
            ));
        }
        if let Some(t) = &mut self.trace {
            for o in &after.open {
                t.push(format!("      open {:02x} {}", o.id[31], kinds(&o.holds)));
            }
            t.push(format!(
                "      copies differ {} saving {}, vaults of the plan {:?}",
                after.said.differ,
                after.said.saving,
                after
                    .said
                    .saved_into
                    .iter()
                    .map(|x| (x.0[31], x.1))
                    .collect::<Vec<_>>()
            ));
            if after_lock {
                for (name, id, holds) in &after.sealed {
                    let id = id.map(|id| id[31]);
                    t.push(format!("      sealed {name} {id:02x?} holds {holds:?}"));
                }
            }
            for (id, holds) in &self.closed {
                t.push(format!("      closed {:02x} {}", id[31], kinds(holds)));
            }
        }
        if step == Step::ByHand {
            let now = self.places(&after);
            let fewer = had.iter().filter(|(s, n)| now.get(s).unwrap_or(&0) < n);
            self.by_hand.extend(fewer.map(|(s, _)| s.clone()));
        }
        // Counted by the strings of one bundle, and those of another after it, nothing is told.
        let had = if self.bundle == bundle {
            had
        } else {
            BTreeMap::new()
        };
        self.rules(step, &before, &after, &had, after_lock);
        // Said here: the way on past the lock would put it right.
        if after_lock && accepted {
            let why = after.flow.iter().flat_map(|f| f.why.iter().flatten());
            if why.clone().any(|p| matches!(p, Problem::NotWhole(..))) {
                self.fault(1, "Lock and write was taken, and a stick is refused".into());
            }
        }
    }

    /// The vaults the flow knows by number, one made past the lock among them, and what its plan puts
    /// in each.
    fn vaults_of(&mut self, look: &Look) {
        let Some(flow) = &look.flow else { return };
        self.numbers.extend(flow.vaults.iter().copied());
        let Some(plan) = self.flow_plan(look) else {
            return;
        };
        for sha in core::mem::take(&mut self.fresh) {
            self.sealed_under.insert(sha, plan.text.clone());
        }
        for (v, id) in &flow.vaults {
            let wants = plan.vaults.get(v).into_iter().flatten().cloned();
            self.put.entry(*id).or_default().extend(wants);
        }
    }

    fn plan(&self, answers: &Answers) -> Plan {
        Plan::of(&self.truth, answers, &self.order)
    }

    /// The order the loaded wallet's keys are in, read off its description.
    fn order_of(&mut self, look: &Look) {
        let all: Vec<usize> = (0..self.truth.seeds.len()).collect();
        let Some((_, text)) = look.wallets.first() else {
            if self.order.is_empty() {
                (self.order, self.flow_order) = (all.clone(), all);
            }
            return;
        };
        let at = |i: &usize| {
            let fp = faraday_keys::fp_text(self.truth.seeds[*i].fp);
            text.to_lowercase().find(&*fp)
        };
        let mut order = all;
        order.sort_by_key(at);
        self.order = order;
    }

    /// The answers of a kept flow.
    fn flow_plan(&self, look: &Look) -> Option<Plan> {
        let text = &look.flow.as_ref()?.answers;
        let answers = Answers::from_text(&self.truth.shape(), text)?;
        let mut plan = Plan::of(&self.truth, &answers, &self.flow_order);
        // As the flow keeps it: read for what the seeds have, it may gain lines the app, with no key
        // loaded, never wrote.
        plan.text = crate::plan::bare(text);
        Some(plan)
    }

    /// Rules 1 and 4 of the files a Lock and write sealed.
    fn locked(&mut self, answers: &Answers) {
        let plan = self.plan(answers);
        let met = self.flow_met.clone();
        self.keeps("Lock and write was taken", &plan, &met);
        for &v in plan.vaults.keys() {
            let holds = self.numbers.get(&v).and_then(|id| self.closed.get(id));
            match holds.cloned() {
                Some(holds) => self.claim("Lock and write sealed", &plan, v, &holds),
                None => self.fault(1, "Lock and write took a plan with no vault for one".into()),
            }
        }
    }

    /// Which keys with another passphrase came with `step`, and which of them wait by themselves: held
    /// as a vault was locked, by itself or with all of them, but for a Lock and write (`taken`).
    fn other_waits(&mut self, step: Step, before: &Look, after: &Look, taken: bool) {
        if let Step::LoadOther(n) = step {
            let seed = n as usize % self.truth.seeds.len();
            let new = |k: &&look::Key| !before.keys.iter().any(|b| b.fp == k.fp);
            self.others
                .extend(after.keys.iter().filter(new).map(|k| (k.fp, seed)));
        }
        let stays = |id: Id| after.open.iter().any(|o| o.id == id);
        // A vault opened and locked within the step is in neither look.
        let behind = core::mem::take(&mut self.locked_behind);
        let locked = behind || before.open.iter().any(|o| !stays(o.id));
        if locked && !taken {
            let held = before.keys.iter().filter(|k| k.held).map(|k| k.fp);
            let others = held.filter(|fp| self.others.iter().any(|(o, _)| o == fp));
            self.waits.extend(others);
        }
    }

    /// Rule 7 of the files the lock wrote: `taken`, it was a Lock and write.
    fn marked(&mut self, before: &Look, taken: bool) {
        for i in 0..self.truth.seeds.len() {
            let (fp, words) = (self.truth.seeds[i].fp, self.truth.seeds[i].words.clone());
            if !before.keys.iter().any(|k| k.fp == fp && k.held) {
                continue;
            }
            let name = faraday_keys::fp_text(fp);
            let flow = before.flow.as_ref();
            let kept = flow.is_some_and(|f| f.held.contains(&name));
            let says: Vec<bool> = self
                .marks
                .iter()
                .filter(|(w, _)| *w == words)
                .map(|(_, pending)| *pending)
                .collect();
            let other_waits = before
                .keys
                .iter()
                .any(|k| k.held && self.waits.contains(&k.fp) && self.others.contains(&(k.fp, i)));
            if taken && says.contains(&true) && !other_waits {
                self.fault(
                    7,
                    "Lock and write sealed a key as waiting for its backup".into(),
                );
            }
            if !taken && !kept && says.contains(&false) {
                self.fault(
                    7,
                    "a lock sealed a key that waits and did not say so".into(),
                );
            }
        }
    }

    /// The keys here while Back up is begun are ones its plan is to keep; none once it is not.
    fn meet(&mut self, look: &Look) {
        if !look.said.begun {
            self.met.clear();
            self.proved.clear();
            return;
        }
        self.prove(look);
        for (i, seed) in self.truth.seeds.iter().enumerate() {
            let mut keys = look.keys.iter();
            if let Some(k) = keys.find(|k| k.placed && k.fp == seed.fp) {
                *self.met.entry(i).or_default() |= k.pass && !seed.pass.is_empty();
            }
        }
    }

    /// Which papers count past the lock: those whose item is done where the checklist lists it, and
    /// where it no longer does those the plan has left as they were.
    fn prove(&mut self, look: &Look) {
        if look.said.past_lock {
            return;
        }
        let plan = self.plan(&look.said.answers);
        for (n, &i) in self.order.iter().enumerate() {
            let words = (Item::Copy(n), Secret::Words(i), &plan.words_on_paper);
            let pass = (Item::Passphrase(n), Secret::Pass(i), &plan.on_paper);
            let strings = (Item::Codex32(n), Secret::Papers(i), &plan.strings_on_paper);
            for (item, secret, papers) in [words, pass, strings] {
                let on = papers.get(&i).cloned().unwrap_or_default();
                let listed = look.said.rows.iter().find(|r| r.0 == item).map(|r| r.1);
                let holds = listed.unwrap_or_else(|| self.proved.get(&secret) == Some(&on));
                if holds && !on.is_empty() {
                    self.proved.insert(secret, on);
                } else {
                    self.proved.remove(&secret);
                }
            }
        }
    }

    /// Rule 6: `says` it is done by `plan`, with the keys of `met` here since it was begun.
    fn keeps(&mut self, says: &str, plan: &Plan, met: &BTreeMap<usize, bool>) {
        let was = self.faults.len();
        for (i, pass) in met {
            if !plan.words.contains(i) {
                self.fault(6, format!("{says}, a seed kept nowhere"));
            }
            if *pass && !plan.passes.contains(i) {
                self.fault(6, format!("{says}, a passphrase kept nowhere"));
            }
        }
        if self.faults.len() > was
            && let Some(t) = &mut self.trace
        {
            t.push(format!("      kept nowhere by {}", plan.map));
        }
    }

    /// Something says vault `v` of `plan`, which holds `holds`, is as the plan wants it.
    fn claim(&mut self, says: &str, plan: &Plan, v: usize, holds: &[Kept]) {
        for want in plan.lacks(&self.truth, v, holds) {
            let kind = match want {
                Want::Seed(..) => "a seed",
                Want::Pass(_) => "a passphrase",
                Want::String(..) => "a string",
                Want::Share(_) => "a share",
                Want::Wallet => "the description",
                Want::Plan => "the plan as it is",
            };
            let old = matches!(want, Want::String(i, _) if holds.iter().any(|k| {
                matches!(k, Kept::String(s) if self.truth.seeds[i].old.contains(s))
            }));
            let old = if old {
                ", an old string in its place"
            } else {
                ""
            };
            self.fault(1, format!("{says}, lacking {kind}{old}"));
        }
        let named = self.named.get(&v).cloned().unwrap_or_default();
        for stray in plan.strays(&self.truth, v, holds) {
            // Named on the vault's item, it is the person's to know.
            if named.contains(&stray) {
                continue;
            }
            let kind = stray.split(' ').next().unwrap_or_default();
            let beside = if stray.contains("beside") {
                " beside its words"
            } else {
                ""
            };
            self.fault(4, format!("{says}, with another vault's {kind}{beside}"));
        }
    }

    /// Rules 1 and 4 of the file of digest `sha` that a stick has of vault `v`. One sealed before the
    /// plan last changed, which the change left as it was, keeps the plan it was sealed under
    /// (`docs/BACKUP-FLOW.md` §15.7): counted, and no fault.
    fn claim_written(&mut self, plan: &Plan, v: usize, (holds, sha): (&[Kept], Id)) {
        let lacks = plan.lacks(&self.truth, v, holds);
        let under = self.sealed_under.get(&sha).filter(|t| **t != plan.text);
        let kept = |t: &&String| {
            let of = |k: &Kept| matches!(k, Kept::Plan(p) if crate::plan::bare(p) == **t);
            holds.iter().any(of)
        };
        if lacks.contains(&Want::Plan) && under.filter(kept).is_some() {
            self.did.insert("kept the plan it was sealed under");
            let mut now = holds.to_vec();
            now.push(Kept::Plan(plan.text.clone()));
            self.claim("A stick is written", plan, v, &now);
            return;
        }
        self.claim("A stick is written", plan, v, holds);
    }

    /// Rule 4 of what this backup itself put in vault `v` and its plan no longer does: it is taken
    /// out, or named. A string the plan lists nowhere stays (`docs/CODEX32.md` §9.5).
    fn taken_off(&mut self, says: &str, plan: &Plan, (v, id): (usize, Id), holds: &[Kept]) {
        for kind in self.still_there(plan, (v, id), holds) {
            self.fault(4, format!("{says}, with {kind} its plan took out"));
        }
    }

    /// What of `holds` the backup put in vault `v` and `plan` took out.
    fn still_there(&self, plan: &Plan, (v, id): (usize, Id), holds: &[Kept]) -> Vec<&'static str> {
        let put = self.put.get(&id).cloned().unwrap_or_default();
        let first = self.first.get(&id).cloned().unwrap_or_default();
        let here = plan.vaults.get(&v).cloned().unwrap_or_default();
        let mut out = Vec::new();
        for k in holds.iter().filter(|k| !first.contains(k)) {
            let is = |w: &Want| plan.has(&self.truth, core::slice::from_ref(k), w);
            let kind = match put.iter().find(|w| is(w)) {
                Some(Want::Seed(..)) => "a seed",
                Some(Want::Pass(_)) => "a passphrase",
                Some(Want::Wallet) => "the description",
                _ => continue,
            };
            if !here.iter().any(is) {
                out.push(kind);
            }
        }
        out
    }

    /// Where each secret is held now: the session, a vault open or closed, a stick.
    fn places(&mut self, look: &Look) -> BTreeMap<Secret, usize> {
        let mut out: BTreeMap<Secret, usize> = BTreeMap::new();
        for (i, seed) in self.truth.seeds.iter().enumerate() {
            if let Some(key) = look.keys.iter().find(|k| k.fp == seed.fp) {
                *out.entry(Secret::Words(i)).or_default() += 1;
                if key.pass || seed.pass.is_empty() {
                    *out.entry(Secret::Pass(i)).or_default() += 1;
                }
                for (n, s) in seed.strings.iter().enumerate() {
                    if s.chars().nth(8).is_some_and(|x| key.strings.contains(&x)) {
                        *out.entry(Secret::String(i, n)).or_default() += 1;
                    }
                }
            }
        }
        for holds in &self.vaults_now(look) {
            for (i, seed) in self.truth.seeds.iter().enumerate() {
                let keys = holds.iter().filter(|k| self.truth.is_seed(i, k));
                for k in keys {
                    *out.entry(Secret::Words(i)).or_default() += 1;
                    if matches!(k, Kept::Key { pass: Some(p), .. } if *p == seed.pass) {
                        *out.entry(Secret::Pass(i)).or_default() += 1;
                    }
                }
                if holds
                    .iter()
                    .any(|k| matches!(k, Kept::Pass(p) if *p == seed.pass))
                {
                    *out.entry(Secret::Pass(i)).or_default() += 1;
                }
                for (n, s) in seed.strings.iter().enumerate() {
                    if holds.contains(&Kept::String(s.clone())) {
                        *out.entry(Secret::String(i, n)).or_default() += 1;
                    }
                }
            }
        }
        out
    }

    /// What each vault holds now, open or closed, and each vault file on a stick.
    fn vaults_now(&mut self, look: &Look) -> Vec<Vec<Kept>> {
        let open: Vec<Id> = look.open.iter().map(|o| o.id).collect();
        let closed = self.closed.iter().filter(|(id, _)| !open.contains(id));
        let mut all: Vec<Vec<Kept>> = closed.map(|(_, holds)| holds.clone()).collect();
        all.extend(look.open.iter().map(|o| o.holds.clone()));
        let sticks: Vec<Vec<u8>> = self
            .m
            .sticks
            .iter()
            .flat_map(|s| s.1.iter())
            .filter(|(n, _)| n.ends_with(".kdbx"))
            .map(|(_, b)| b.clone())
            .collect();
        for bytes in sticks {
            all.extend(self.file(&bytes).map(|f| f.1));
        }
        all
    }

    /// The rules after `step`.
    fn rules(
        &mut self,
        step: Step,
        before: &Look,
        after: &Look,
        had: &BTreeMap<Secret, usize>,
        locked: bool,
    ) {
        for o in &after.open {
            self.closed.insert(o.id, o.holds.clone());
        }
        let said = &after.said;
        if said.begun && !said.past_lock {
            let words = |p: &Part| match *p {
                Part::Passphrase(i) => format!("passphrase {} beside its words", self.order[i]),
                Part::String(i, j) => {
                    let index = faraday_plan::codex32::index_char(j);
                    format!("string {} {index}", self.order[i])
                }
                Part::OldString(i, j) => {
                    let index = faraday_plan::codex32::index_char(j);
                    format!("string {} {index}, rotated away", self.order[i])
                }
                other => format!("{other:?}"),
            };
            let named = said.stays.iter();
            self.named = named
                .map(|(v, parts)| (*v, parts.iter().map(words).collect()))
                .collect();
        }
        for (i, j) in &said.checked {
            let other = self.typed.get(j).is_some_and(|b| *b != self.bundle);
            if self.order[*i] == 0 && other {
                let what = "A string of another bundle than the key's reads checked";
                self.fault(1, what.into());
            }
        }
        if said.begun && !said.planning && said.past_lock {
            self.fault(1, "A checklist stands past the lock".into());
        }
        if said.begun && !said.planning && !said.past_lock {
            let plan = self.plan(&said.answers);
            let mut ids: Vec<Id> = Vec::new();
            for (item, done) in &said.rows {
                let Item::Vault(v) = *item else { continue };
                if !done {
                    continue;
                }
                // The vault it was saved into.
                let is = |s: &&(Id, Option<usize>)| s.1 == Some(v);
                let id = said.saved_into.iter().find(is).map(|s| s.0);
                if let Some(id) = id {
                    if ids.contains(&id) {
                        self.fault(1, "One vault file is done as two of the plan's".into());
                    }
                    ids.push(id);
                }
                match id.and_then(|id| self.closed.get(&id)).cloned() {
                    Some(holds) => self.claim("The vault's item is done", &plan, v, &holds),
                    None => self.fault(1, "The vault's item is done with no vault".into()),
                }
            }
        }
        let done = !said.rows.is_empty() && said.rows.iter().all(|r| r.1);
        if said.begun
            && !said.planning
            && done
            && matches!(said.onward, faraday_kernel::Onward::Ready)
        {
            let plan = self.plan(&said.answers);
            let met = self.met.clone();
            self.keeps("The checklist is done", &plan, &met);
        }
        // The sticks are of the bundle meant at the lock, whichever the key is loaded from since.
        let since = after.flow.is_some() && self.bundle != self.flow_bundle;
        if since {
            self.other_bundle();
        }
        self.let_go(before, after);
        self.flow_says(before, after);
        if since {
            self.other_bundle();
        }
        let own = matches!(
            step,
            Step::Delete(..)
                | Step::ByHand
                | Step::Remove(_)
                | Step::Again(_)
                | Step::Other(_)
                | Step::RemoveAll
                | Step::Lock
                | Step::Older(_)
                | Step::Behind(_)
        );
        if !own && !locked {
            let now = self.places(after);
            // Paper proved before the lock is a place (`prove`); none is made after it.
            let plan = self.flow_plan(after);
            let (words, passes) = plan
                .map(|p| (p.words_on_paper, p.on_paper))
                .unwrap_or_default();
            let checked = self.checked.clone();
            let kept = |s: &Secret| match s {
                Secret::Words(i) => words.contains_key(i) && checked.contains(s),
                Secret::Pass(i) => passes.contains_key(i) && checked.contains(s),
                Secret::String(..) | Secret::Papers(_) => false,
            };
            let gone = had.keys().filter(|s| !now.contains_key(s) && !kept(s));
            for secret in gone {
                let by_hand = self.by_hand.contains(secret);
                let excused = match *secret {
                    // A copy of the seed whole may go while its strings give it back.
                    Secret::Words(i) if !self.truth.seeds[i].strings.is_empty() => {
                        self.comes_back(after, i)
                    }
                    Secret::String(i, _) => {
                        by_hand && self.bundle == self.flow_bundle && self.comes_back(after, i)
                    }
                    _ => by_hand,
                };
                if excused {
                    continue;
                }
                let kind = match secret {
                    Secret::Words(_) => "a seed",
                    Secret::Pass(_) => "a passphrase",
                    Secret::String(..) | Secret::Papers(_) => "a string",
                };
                let name = format!("{step:?}");
                let name = name.split('(').next().unwrap_or_default();
                self.fault(3, format!("{name} took the last copy of {kind}"));
            }
        }
    }

    /// Whether seed `i`, in strings, comes back once a copy of it or of a string is nowhere: from the
    /// seed whole in a vault the plan still puts it in, or in that vault's file on a stick; or from
    /// its set, two of the strings the backup is of in a vault, on a stick or on the plan's papers,
    /// where those were typed back before the lock.
    fn comes_back(&mut self, look: &Look, i: usize) -> bool {
        let now = self.vaults_now(look);
        let has = |s: &&String| {
            let is = |k: &Kept| matches!(k, Kept::String(t) if t == *s);
            now.iter().flatten().any(is)
        };
        // Never by the key loaded, nor by a vault the plan keeps the seed out of.
        let puts = |w: &Want| matches!(w, Want::Seed(s, _) if *s == i);
        let plan = self.flow_plan(look);
        let kept_in: BTreeSet<Id> = plan
            .iter()
            .flat_map(|p| p.vaults.iter())
            .filter(|(_, wants)| wants.iter().any(puts))
            .filter_map(|(v, _)| self.numbers.get(v).copied())
            .collect();
        let whole = |holds: &Vec<Kept>| holds.iter().any(|k| self.truth.is_seed(i, k));
        let in_vault = kept_in.iter().filter_map(|id| self.closed.get(id));
        let mut seed_whole = (in_vault.into_iter().any(whole), false);
        let seed = &self.truth.seeds[i];
        let its = if self.bundle == self.flow_bundle {
            seed.strings.clone()
        } else {
            seed.old.clone()
        };
        let kept = its.iter().filter(has).filter_map(|s| s.chars().nth(8));
        let mut left: BTreeSet<char> = kept.collect();
        let files: Vec<Vec<u8>> = self
            .m
            .sticks
            .iter()
            .flat_map(|s| s.1.values().cloned())
            .collect();
        let mut on_sticks = BTreeSet::new();
        for bytes in files {
            let (id, holds) = self.file(&bytes).unwrap_or_default();
            seed_whole.1 |= kept_in.contains(&id) && holds.iter().any(|k| self.truth.is_seed(i, k));
            let of = |c: &char| {
                let is = |s: &&String| s.chars().nth(8) == Some(*c);
                its.iter()
                    .filter(is)
                    .any(|s| holds.contains(&Kept::String(s.clone())))
            };
            on_sticks.extend(left.iter().copied().filter(of));
        }
        let mut said = Left {
            on_sticks,
            in_vaults: left.clone(),
            papers: BTreeSet::new(),
            whole: seed_whole,
        };
        if self.papers_count
            && self.checked.contains(&Secret::Papers(i))
            && let Some(plan) = self.flow_plan(look)
        {
            let papers = plan.paper_strings.iter().filter(|(s, _)| *s == i);
            said.papers = papers.map(|(_, index)| *index).collect();
            left.extend(said.papers.iter().copied());
        }
        self.left.push(said);
        seed_whole.0 || seed_whole.1 || left.len() >= 2
    }

    /// Faults 1 of a stick whose file of a vault holds what the vault holds now, its copy of the plan
    /// changed by `to`.
    pub fn written_with(&mut self, to: impl Fn(&str) -> String) -> Vec<String> {
        let look = self.m.look();
        let plan = self.flow_plan(&look).expect("a backup past its lock");
        let had = core::mem::take(&mut self.faults);
        for (&v, wants) in &plan.vaults {
            let id = self.numbers.get(&v).filter(|_| wants.contains(&Want::Plan));
            let Some(holds) = id.and_then(|id| self.closed.get(id)) else {
                continue;
            };
            let change = |k: &Kept| match k {
                Kept::Plan(t) => Kept::Plan(to(t)),
                k => k.clone(),
            };
            let holds: Vec<Kept> = holds.iter().map(change).collect();
            self.claim_written(&plan, v, (&holds, [0; 32]));
        }
        let new = core::mem::replace(&mut self.faults, had);
        new.into_iter().map(|f| f.what).collect()
    }

    /// What of seed `i` `plan` keeps in a vault or on a stick is on no written stick.
    fn off_the_sticks(&mut self, plan: &Plan, i: usize) -> Vec<String> {
        let sticks: Vec<Vec<u8>> = self
            .m
            .sticks
            .iter()
            .flat_map(|s| s.1.values().cloned())
            .collect();
        let vaults: Vec<Vec<Kept>> = sticks
            .iter()
            .filter_map(|b| self.file(b))
            .map(|f| f.1)
            .collect();
        let of = |w: &&Want| match w {
            Want::Seed(n, _) | Want::Pass(n) | Want::String(n, _) => *n == i,
            _ => false,
        };
        let mut out: Vec<String> = plan
            .vaults
            .values()
            .flat_map(|w| w.iter().filter(of))
            .filter(|w| !vaults.iter().any(|h| plan.has(&self.truth, h, w)))
            .map(|w| {
                let w = format!("{w:?}");
                w.split('(').next().unwrap_or_default().to_lowercase()
            })
            .collect();
        if plan.files.contains(&i) && sticks.is_empty() {
            out.push("file".into());
        }
        out.sort();
        out.dedup();
        out
    }

    /// Rule 2.
    fn let_go(&mut self, before: &Look, after: &Look) {
        for i in 0..self.truth.seeds.len() {
            let fp = self.truth.seeds[i].fp;
            let held = |l: &Look| l.keys.iter().find(|k| k.fp == fp).map(|k| k.held);
            if held(before) == Some(true) && held(after) == Some(false) {
                let plan = self.plan(&after.said.answers);
                for what in self.off_the_sticks(&plan, i) {
                    self.fault(2, format!("a held key let go, its {what} on no stick"));
                }
            }
            let name = faraday_keys::fp_text(fp);
            let waits = |l: &Look| l.flow.as_ref().is_some_and(|f| f.held.contains(&name));
            let done = after
                .flow
                .as_ref()
                .is_some_and(|f| f.step == FlowStep::Done);
            if waits(before)
                && (done || !waits(after))
                && let Some(plan) = self.flow_plan(before)
            {
                for what in self.off_the_sticks(&plan, i) {
                    self.fault(2, format!("the flow let a key go, its {what} on no stick"));
                }
            }
        }
    }

    /// Rules 1 and 4 of what the backup flow says of its sticks.
    fn flow_says(&mut self, before: &Look, after: &Look) {
        let Some(flow) = &after.flow else { return };
        let was = before.flow.as_ref().map(|f| &f.sticks);
        let now_done = flow.step == FlowStep::Done
            && before
                .flow
                .as_ref()
                .is_none_or(|f| f.step != FlowStep::Done);
        if was == Some(&flow.sticks) && !now_done {
            return;
        }
        let Some(plan) = self.flow_plan(after) else {
            return;
        };
        let mut on: BTreeSet<usize> = BTreeSet::new();
        for (name, sha) in flow.sticks.iter().flatten().flatten() {
            if !name.as_str().ends_with(".kdbx") {
                continue;
            }
            let all = self.m.sticks.iter().flat_map(|s| s.1.values());
            let file = all
                .filter(|b| faraday_crypto::sha256(b) == *sha)
                .map(|b| b.to_vec())
                .next();
            let Some((id, holds)) = file.and_then(|b| self.file(&b)) else {
                self.fault(1, "a stick said to be written has no such file".into());
                continue;
            };
            let v = self.numbers.iter().find(|n| *n.1 == id).map(|n| *n.0);
            if let Some(v) = v {
                on.insert(v);
                self.claim_written(&plan, v, (&holds, *sha));
                self.taken_off("A stick is written", &plan, (v, id), &holds);
            }
        }
        if flow.step == FlowStep::Done {
            let met = self.flow_met.clone();
            self.keeps("The flow is done", &plan, &met);
            for v in plan.vaults.keys() {
                if !on.contains(v) {
                    self.fault(1, "The flow is done, a vault on no stick".into());
                }
            }
        }
    }

    /// Opens the page of the open vault that is `n`th.
    fn show_vault(&mut self, look: &Look, n: usize) {
        let Some(file) = look.open.get(n).and_then(|o| o.file) else {
            return;
        };
        self.shown = look.open.get(n).map(|o| o.id);
        let name = look.files.iter().find(|f| f.0 == file).map(|f| f.1.clone());
        self.m.send(Addr::Vaults(faraday_vaults::Msg::FileAsked(
            file,
            Text::of(&name.unwrap_or_default()),
            VaultAsk::ViewContents,
        )));
    }

    fn contents(&mut self, at: faraday_keys::vault::VaultId, edit: faraday_vault_contents::Edit) {
        self.m
            .send(Addr::Vaults(faraday_vaults::Msg::Edit(at, Box::new(edit))));
    }

    /// The step's presses. True where it was Lock and write.
    fn apply(&mut self, step: Step, look: &Look) -> bool {
        let pick = |n: u32, of: usize| (of > 0).then(|| n as usize % of.max(1));
        let seeds = self.truth.seeds.len();
        match step {
            Step::Next(a) => return self.next(a, look),
            Step::Load(n) => {
                self.load(n as usize % seeds, come(n >> 8));
                if look.wallets.is_empty() {
                    self.load_wallet();
                }
            }
            Step::Other(n) if self.truth.kind.has_strings() && !self.lost => {
                self.other_bundle();
                let n = n - n % seeds as u32;
                self.apply(Step::Again(n), look);
                let fp = self.truth.seeds[0].fp;
                if !self.m.look().keys.iter().any(|k| k.fp == fp) {
                    // Refused, a stick in: no key has come from the other bundle.
                    self.other_bundle();
                } else if going(look) {
                    self.read_items();
                }
            }
            Step::Again(n) | Step::Other(n) => {
                let i = n as usize % seeds;
                if let Some(k) = look.keys.iter().find(|k| k.fp == self.truth.seeds[i].fp) {
                    self.m.act(Do::RemoveKey(k.id));
                }
                self.load(i, come(n >> 8));
                if look.wallets.is_empty() {
                    self.load_wallet();
                }
            }
            Step::LoadOther(n) => {
                let i = n as usize % seeds;
                if self.truth.seeds[i].form != truth::Form::Codex32 {
                    let (key, pass) = self.truth.input(i, Come::Whole, Some("another"));
                    self.m.act(Do::AddKey(key, pass));
                }
            }
            Step::Remove(n) => {
                if let Some(n) = pick(n, look.keys.len()) {
                    self.m.act(Do::RemoveKey(look.keys[n].id));
                }
            }
            Step::RemoveAll => self.m.act(Do::RemoveAll),
            Step::Unlock(n) => {
                let open: Vec<Id> = look.open.iter().map(|o| o.id).collect();
                let shut = self.newest.iter().filter(|(id, _)| !open.contains(*id));
                let shut: Vec<String> = shut.map(|(_, name)| name.clone()).collect();
                if let Some(at) = pick(n, shut.len()) {
                    // Kept locked one time in four, but not at the end.
                    let open = n < 1 << 7 || !(n >> 7).is_multiple_of(4);
                    self.unlock_or_keep(&shut[at], open);
                }
            }
            Step::Older(n) => {
                let open: Vec<Id> = look.open.iter().map(|o| o.id).collect();
                let shut: Vec<Vec<u8>> = self
                    .older
                    .iter()
                    .filter(|o| !open.contains(&o.0))
                    .map(|o| o.1.clone())
                    .collect();
                if let Some(at) = pick(n, shut.len()) {
                    let name = format!("older{}.kdbx", self.steps);
                    self.m.act(Do::Bring(Text::of(&name), shut[at].clone()));
                    self.unlock(&name);
                }
            }
            Step::Behind(n) => {
                let open: Vec<Id> = look.open.iter().map(|o| o.id).collect();
                self.apply(Step::Older(n), look);
                let look = self.m.look();
                let at = look.open.iter().position(|o| !open.contains(&o.id));
                if let Some(at) = at {
                    self.apply(Step::LockOne(at as u32), &look);
                    let now = self.m.look();
                    self.locked_behind = !now.open.iter().any(|o| o.id == look.open[at].id);
                }
            }
            Step::LockOne(n) => {
                if let Some(n) = pick(n, look.open.len()) {
                    let pass = SecretText::of(read::PASS);
                    self.m.send(Addr::Vaults(faraday_vaults::Msg::Rekey(
                        look.open[n].at,
                        Box::new(faraday_vault_contents::Rekey::Passphrase(pass)),
                    )));
                    let look = self.m.look();
                    self.files_again(&look);
                }
            }
            Step::Current(n) => {
                if let Some(n) = pick(n, look.open.len()) {
                    self.show_vault(look, n);
                }
            }
            Step::Delete(v, r) => {
                if let Some(v) = pick(v, look.open.len())
                    && let Some(r) = pick(r, look.open[v].records)
                {
                    let edit = faraday_vault_contents::Edit::Delete(r);
                    self.contents(look.open[v].at, edit);
                }
            }
            Step::Move(v, r) => self.move_record(look, v, r),
            Step::Lock => self.m.send(Addr::App(root::Msg::Lock)),
            Step::Begin => self.begin(look),
            Step::Change => self.m.area(back(Own::ChangePlan)),
            Step::StickIn(n) => self.put_stick(n as usize % STICKS.len()),
            Step::StickOut => self.pull_stick(),
            Step::ByHand => self.by_hand(),
            Step::FromKey(n) => {
                let fp = self.truth.seeds[n as usize % seeds].fp;
                if !look.keys.iter().any(|k| k.fp == fp) {
                    self.load(n as usize % seeds, Come::Whole);
                }
                if look.wallets.is_empty() {
                    self.load_wallet();
                }
                let keys = self.m.look().keys;
                if let Some(k) = keys.iter().find(|k| k.fp == fp) {
                    self.proved.clear();
                    self.m.area(AreaMsg::BackUpKey(k.id));
                    self.did.insert("begun from a key");
                }
            }
            Step::MoveVault(..) | Step::OffVault(_) | Step::MoveBack | Step::Press(_)
                if look.flow.is_some() =>
            {
                if going(look) {
                    self.past_board();
                    let look = self.m.look();
                    self.on_the_board(step, &look);
                }
            }
            _ => self.on_the_board(step, look),
        }
        false
    }

    /// The board of a backup past its lock, from the wallet's Back up.
    fn past_board(&mut self) {
        self.pull_stick();
        if self.m.look().wallets.is_empty() {
            self.load_wallet();
        }
        let look = self.m.look();
        if !look.said.begun {
            self.begin(&look);
        }
    }

    /// Each vault of the plan is unlocked, what the plan does not put there deleted, what it lacks
    /// copied from another open vault, and Faraday locked.
    fn by_hand(&mut self) {
        self.pull_stick();
        for id in self.numbers.values().copied().collect::<Vec<Id>>() {
            if !self.m.look().open.iter().any(|o| o.id == id)
                && let Some(name) = self.newest.get(&id).cloned()
            {
                self.unlock(&name);
            }
        }
        for _ in 0..12 {
            let look = self.m.look();
            let Some(plan) = self.flow_plan(&look) else {
                return;
            };
            let vaults = look.flow.iter().flat_map(|f| f.vaults.iter());
            let mut open =
                vaults.filter_map(|(v, id)| Some((*v, look.open.iter().find(|o| o.id == *id)?)));
            // What comes first, so that nothing is deleted before its copy is made.
            let comes = open.clone().find_map(|(v, to)| {
                let lacks = plan.lacks(&self.truth, v, &to.holds);
                look.open.iter().filter(|o| o.id != to.id).find_map(|from| {
                    let one = |k: &Kept| {
                        let k = core::slice::from_ref(k);
                        lacks.iter().any(|w| plan.has(&self.truth, k, w))
                    };
                    let n = from.holds.iter().position(one)?;
                    Some((from.at, to.at, from.places[n]))
                })
            });
            if let Some((from, to, at)) = comes {
                root::want_staged(from, to, at, false);
                self.m.look();
                if let Some(edit) = root::take_staged() {
                    self.contents(to, edit);
                }
                continue;
            }
            let goes = open.find_map(|(v, o)| {
                let first = self.first.get(&o.id).cloned().unwrap_or_default();
                let all = plan.beyond(&self.truth, v, &o.holds);
                let n = all.into_iter().find(|&n| !first.contains(&o.holds[n]))?;
                Some((o.at, o.places[n]))
            });
            let Some((at, n)) = goes else { break };
            self.contents(at, faraday_vault_contents::Edit::Delete(n));
        }
        self.did.insert("filled by hand");
        self.m.send(Addr::App(root::Msg::Lock));
    }

    fn move_record(&mut self, look: &Look, v: u32, r: u32) {
        if look.open.len() < 2 {
            return;
        }
        let v = v as usize % look.open.len();
        let to = (v + 1) % look.open.len();
        let Some(r) = (look.open[v].records > 0).then(|| r as usize % look.open[v].records) else {
            return;
        };
        root::want_staged(look.open[v].at, look.open[to].at, r, true);
        self.m.look();
        if let Some(edit) = root::take_staged() {
            self.contents(look.open[v].at, edit);
        }
    }

    /// Save into the vault on show asked for the string whose paper is lost, and another open vault
    /// holds it: on that vault's page the person presses **Move to**, or **Copy to** where the plan
    /// puts the string in more vaults than one. False where there is no such string to be had.
    fn lost_string_brought(&mut self, i: usize, j: usize) -> bool {
        let index = faraday_plan::codex32::index_char(j);
        let lost = self.truth.seeds[0].strings.get(2);
        let asked = self.truth.string(0, index).map(str::to_string);
        if !self.lost || self.order.get(i) != Some(&0) || lost != asked.as_ref() {
            return false;
        }
        let Some(lost) = asked else { return false };
        let look = self.m.look();
        let Some(to) = look.open.iter().find(|o| Some(o.id) == self.shown) else {
            return false;
        };
        let string = Kept::String(lost);
        let has = |o: &crate::look::OpenVault| o.holds.iter().position(|k| *k == string);
        let others = look.open.iter().filter(|o| o.id != to.id);
        let Some((from, n)) = others.into_iter().find_map(|o| Some((o, has(o)?))) else {
            return false;
        };
        let plan = self.plan(&look.said.answers);
        let wants = |w: &&Vec<Want>| w.contains(&Want::String(0, index));
        let mv = plan.vaults.values().filter(wants).count() < 2;
        root::want_staged(from.at, to.at, from.places[n], mv);
        self.m.look();
        if let Some(edit) = root::take_staged() {
            self.contents(if mv { from.at } else { to.at }, edit);
        }
        true
    }

    fn put_stick(&mut self, n: usize) {
        self.pull_stick();
        self.m.stick(n, true);
        self.stick = Some(n);
    }

    fn pull_stick(&mut self) {
        if let Some(n) = self.stick.take() {
            self.m.stick(n, false);
        }
    }

    fn begin(&mut self, look: &Look) {
        if let Some(w) = look.wallets.first() {
            self.met.clear();
            self.proved.clear();
            self.readied = false;
            // What a backup left unfinished put in a vault was there before this one.
            if !look.said.begun && look.flow.is_none() {
                self.first = self.closed.clone();
                let open = look.open.iter().map(|o| (o.id, o.holds.clone()));
                self.first.extend(open);
                self.put.clear();
            }
            self.m.area(back(Own::Begin {
                wallet: w.0,
                from: faraday_backup::From::Wallet,
            }));
        }
    }

    /// A step on the plan's board, by what the board draws.
    fn on_the_board(&mut self, step: Step, look: &Look) {
        if !look.said.begun {
            return;
        }
        if !look.said.planning {
            self.m.area(back(Own::ChangePlan));
        }
        // The board takes no change until Customize.
        if !look.said.answers.custom {
            self.m.area(board(BoardPress::Customize));
        }
        let look = self.m.look();
        let Some(b) = &look.said.board else { return };
        let mut zones: Vec<Zone> = Vec::new();
        let mut placed: Vec<Chip> = Vec::new();
        let mut paper: Vec<Zone> = Vec::new();
        for place in &b.places {
            paper.push(place.paper.zone);
            placed.extend(place.paper.chips.iter().map(|c| c.chip));
            for vault in place.sticks.iter().flat_map(|s| &s.vaults) {
                zones.push(vault.inside.zone);
                placed.extend(vault.inside.chips.iter().map(|c| c.chip));
            }
        }
        let mut list: Vec<Chip> = b.seeds.iter().chain(&b.passes).map(|e| e.chip).collect();
        list.extend(b.description.iter().map(|e| e.chip));
        list.extend(b.c32.iter().flat_map(|g| g.strings.iter().map(|e| e.chip)));
        // The vaults more often than the paper.
        let mut to = zones.clone();
        to.extend(zones.iter().copied());
        to.extend(paper.first().copied());
        let at = |n: u32, of: usize| (of > 0).then(|| n as usize % of.max(1));
        // A vault is pressed by its number in the plan, which has gaps once one is removed: the one
        // of that number, or whichever.
        let numbers: Vec<usize> = b
            .vaults
            .iter()
            .filter_map(|e| match e.chip {
                Chip::List(Thing::Vault(v)) => Some(v),
                _ => None,
            })
            .collect();
        let numbered = |n: u32| {
            let is = |v: &&usize| **v == n as usize;
            let own = numbers.iter().find(is).copied();
            own.or_else(|| at(n, numbers.len()).map(|n| numbers[n]))
        };
        let mut presses: Vec<BoardPress> = Vec::new();
        match step {
            Step::Ready(n) => {
                let ready = [Ready::PaperAndVault, Ready::TwoVaults, Ready::PaperOnly];
                self.readied = self.truth.kind.has_strings();
                presses.push(BoardPress::Plan(ready[n as usize % 3]));
                presses.push(BoardPress::Customize);
            }
            Step::Place(a, z) => {
                if let (Some(a), Some(z)) = (at(a, list.len()), at(z, to.len())) {
                    presses.push(BoardPress::Menu(list[a]));
                    presses.push(BoardPress::MenuTo(to[z]));
                }
            }
            Step::AllOnPaper => {
                for chip in list {
                    presses.push(BoardPress::Menu(chip));
                    presses.extend(paper.first().copied().map(BoardPress::MenuTo));
                }
            }
            Step::Shift(a, z) => {
                if let (Some(a), Some(z)) = (at(a, placed.len()), at(z, to.len())) {
                    presses.push(BoardPress::Menu(placed[a]));
                    presses.push(BoardPress::MenuVerb(Verb::Move));
                    presses.push(BoardPress::MenuTo(to[z]));
                }
            }
            Step::Off(a) => {
                if let Some(a) = at(a, placed.len())
                    && let Chip::Placed(zone, thing) = placed[a]
                {
                    presses.push(BoardPress::Off(zone, thing));
                }
            }
            Step::Apart(n) => {
                for &chip in &placed {
                    if let Chip::Placed(zone @ Zone::Vault(..), thing @ Thing::Seed(_)) = chip {
                        presses.push(BoardPress::Off(zone, thing));
                    }
                }
                let passes: Vec<Chip> = b.passes.iter().map(|e| e.chip).collect();
                if let (Some(p), Some(z)) = (at(n, passes.len()), at(n, zones.len())) {
                    presses.push(BoardPress::Menu(passes[p]));
                    presses.push(BoardPress::MenuTo(zones[z]));
                }
            }
            Step::AddVault(p) => {
                // The first vault with no stick yet, or a new one.
                let with: Vec<usize> = zones
                    .iter()
                    .filter_map(|z| match z {
                        Zone::Vault(v, ..) => Some(*v),
                        _ => None,
                    })
                    .collect();
                let bare = |b: &BoardView| {
                    let mut chips = b.vaults.iter().map(|e| e.chip);
                    chips.find(|c| matches!(c, Chip::List(Thing::Vault(v)) if !with.contains(v)))
                };
                let mut chip = bare(b);
                if chip.is_none() && with.len() < 3 {
                    self.m.area(board(BoardPress::AddVault));
                    chip = self.m.look().said.board.as_ref().and_then(bare);
                }
                if let Some(chip) = chip {
                    presses.push(BoardPress::Chip(chip));
                    let p = at(p, b.places.len()).unwrap_or(0);
                    presses.push(BoardPress::Zone(Zone::NewStick(p)));
                }
            }
            Step::DropVault(n) => {
                if let Some(v) = numbered(n) {
                    presses.push(BoardPress::RemoveVault(v));
                    presses.push(BoardPress::RemoveVaultSure(v));
                }
            }
            Step::Press(p) => presses.push(p),
            Step::NoPlan => {
                let kept = numbers.iter().filter(|&&v| look.said.answers.keeps_plan(v));
                presses.extend(kept.copied().map(BoardPress::VaultKeeps));
            }
            Step::MoveVault(a, z) => {
                let (a, to) = moved_chip(&placed, &zones, (a, z), true);
                if let Some((thing, from)) = a {
                    self.moved = Some((thing, from, to));
                    presses.extend(moves(thing, Some(from), to));
                }
            }
            Step::OffVault(a) => {
                if let (Some((thing, from)), _) = moved_chip(&placed, &zones, (a, 0), false) {
                    self.moved = Some((thing, from, None));
                    presses.extend(moves(thing, Some(from), None));
                }
            }
            Step::MoveBack => {
                if let Some((thing, from, to)) = self.moved.take() {
                    presses.extend(moves(thing, to, Some(from)));
                }
            }
            Step::Keeps(n) => presses.extend(numbered(n).map(BoardPress::VaultKeeps)),
            _ => {}
        }
        let was = look.said.answers.to_text();
        for p in presses {
            self.m.area(board(p));
        }
        let done = match step {
            Step::MoveVault(..) => "moved between vaults",
            Step::OffVault(_) => "taken off a vault",
            Step::MoveBack => "moved back",
            _ => return,
        };
        if self.m.look().said.answers.to_text() != was {
            self.did.insert(done);
        }
    }

    /// The next thing the backup asks for. True where it was Lock and write.
    fn next(&mut self, a: u32, look: &Look) -> bool {
        let said = &look.said;
        if (!said.begun || said.past_lock || self.to_flow)
            && let Some(flow) = &look.flow
            && flow.step != FlowStep::Done
        {
            let whole = |why: &Option<Problem>| match why {
                Some(Problem::NotWhole(v, _)) => Some(*v),
                _ => None,
            };
            let lacks = flow.why.iter().find_map(whole);
            if lacks.is_some_and(|v| self.good_copy(look, v)) {
                return false;
            }
            match flow.step {
                FlowStep::Vaults | FlowStep::Make | FlowStep::Lock => self.round(look),
                _ => self.flow_on(look),
            }
            return false;
        }
        if !said.begun {
            self.begin(look);
            return false;
        }
        if said.planning {
            self.m.area(back(Own::Checklist));
            return false;
        }
        if said.asks {
            self.m.area(back(Own::Keep(KeepPress::Save)));
            return false;
        }
        let Some(&(item, _)) = said.rows.iter().find(|r| !r.1) else {
            return false;
        };
        self.m.area(back(Own::Open(item)));
        match item {
            Item::Copy(i) => self.m.area(back(Own::Copied { seed: i })),
            Item::Passphrase(i) => self.m.area(back(Own::Phrased { seed: i })),
            Item::ShowDescriptor => self.m.area(back(Own::ShowDescriptor)),
            // From an older bundle one time in eight, where there is one.
            Item::Codex32(_) if (a >> 9) % 8 == 7 && !self.sparing => {
                self.type_old(None);
            }
            // Typed back from the paper three times in four, skipped the rest.
            Item::Codex32(i) if !(a >> 7).is_multiple_of(4) => self.type_strings(i),
            Item::Codex32(i) => {
                for j in said.listed.get(i).cloned().unwrap_or_default() {
                    // Skip asks, and a second press skips.
                    self.m.area(back(Own::OpenString(j)));
                    self.m.area(back(Own::StringSkip));
                    self.m.area(back(Own::StringSkip));
                }
            }
            Item::Vault(v) => {
                self.choose_vault(a, look, v);
                // The person says yes to a replacement three times in four.
                self.save_into(!(a >> 5).is_multiple_of(4));
                self.asked_to_type();
            }
            Item::Sticks => {
                self.m.area(AreaMsg::Backup(FlowMsg::Forward));
                return true;
            }
            Item::Templates | Item::Sheets | Item::Envelopes => {
                self.m.area(AreaMsg::Backup(FlowMsg::Forward));
            }
            Item::PublicFiles | Item::SeedFiles | Item::KefCode(_) | Item::Parts(_) => {
                let name = format!("{item:?}");
                self.beyond
                    .insert(name.split('(').next().unwrap_or_default().to_string());
                self.m.area(AreaMsg::Backup(FlowMsg::Forward));
            }
        }
        false
    }

    /// Past the lock Back up is begun again, with the vaults of the plan that keep it unlocked, but
    /// for one that holds a string, which stays as it is: it makes no checklist.
    fn read_items(&mut self) {
        for id in self.numbers.values().copied().collect::<Vec<Id>>() {
            let holds = self.closed.get(&id).cloned().unwrap_or_default();
            let any = |is: fn(&Kept) -> bool| holds.iter().any(is);
            let plan = any(|k| matches!(k, Kept::Plan(_)));
            if plan
                && !any(|k| matches!(k, Kept::String(_)))
                && let Some(name) = self.newest.get(&id).cloned()
            {
                self.unlock(&name);
            }
        }
        let look = self.m.look();
        self.begin(&look);
        self.m.area(back(Own::Checklist));
        let said = self.m.look().said;
        if said.begun && !said.planning {
            self.fault(1, "A checklist was made past the lock".into());
        }
        self.other_past |= self.bundle != self.flow_bundle;
    }

    /// The person means the other bundle of the first seed's strings from now on.
    fn other_bundle(&mut self) {
        let seed = &mut self.truth.seeds[0];
        core::mem::swap(&mut seed.strings, &mut seed.old);
        self.bundle = !self.bundle;
    }

    /// The strings the person has on paper typed into the item of seed `i` of the plan, each
    /// followed by Continue; one that is not there to be typed is skipped.
    fn type_strings(&mut self, i: usize) {
        self.type_of(i, None, false);
    }

    /// The strings on paper typed from an older bundle under the same name, string `only` alone
    /// where one is given. Only where the session holds a string of the set: with none, nothing
    /// tells one bundle from the other.
    pub fn type_old(&mut self, only: Option<usize>) {
        let look = self.m.look();
        let first = self.order.iter().position(|&n| n == 0);
        let fp = self.truth.seeds[0].fp;
        let holds = |k: &crate::look::Key| k.fp == fp && !k.strings.is_empty();
        if let Some(i) = first.filter(|_| look.said.begun && look.keys.iter().any(holds)) {
            self.type_of(i, only, true);
        }
    }

    /// As [`Model::type_strings`], of the string `only` alone where one is given, by its place, and
    /// from the `old` bundle where that is said.
    fn type_of(&mut self, i: usize, only: Option<usize>, old: bool) {
        self.m.area(back(Own::Open(Item::Codex32(i))));
        let n = self.order[i];
        let seed = &self.truth.seeds[n];
        let strings = if old { &seed.old } else { &seed.strings }.clone();
        for (at, s) in strings.iter().enumerate() {
            let index = s.chars().nth(8).unwrap_or('?');
            let Some(j) = faraday_plan::codex32::index_of(index as u8) else {
                continue;
            };
            // A person opens the strings the item lists.
            let listed = self.m.look().said.listed;
            if only.is_some_and(|only| only != j) || !listed.get(i).is_some_and(|l| l.contains(&j))
            {
                continue;
            }
            self.m.area(back(Own::OpenString(j)));
            if self.lost && at == 2 && !old {
                self.m.area(back(Own::StringSkip));
                self.m.area(back(Own::StringSkip));
                continue;
            }
            for ch in s[3..].chars() {
                self.m.area(back(Own::StringKey(Key::Char(ch))));
            }
            // One that is refused as it is typed leaves what stood there.
            if self.m.look().said.holds {
                self.typed.insert(j, self.bundle != old);
            }
            self.m.area(back(Own::StringNext));
        }
    }

    /// The vault to save the plan's vault `v` into: the one it was, or one no other of the plan's
    /// is; one time in eight whichever.
    fn choose_vault(&mut self, a: u32, look: &Look, v: usize) {
        if look.open.is_empty() {
            let shut: Vec<String> = self.newest.values().cloned().collect();
            let n = (a as usize >> 3) % shut.len();
            self.unlock(&shut[n]);
            return;
        }
        let of = |id: &Id| look.said.saved_into.iter().find(|s| s.0 == *id);
        let own = |o: &&crate::look::OpenVault| of(&o.id).and_then(|s| s.1) == Some(v);
        let plan = self.plan(&look.said.answers);
        // One that holds another vault's seed or passphrase is refused.
        let barred = |o: &crate::look::OpenVault| {
            let strays = plan.strays(&self.truth, v, &o.holds);
            strays
                .iter()
                .any(|s| s.starts_with("seed") || !s.contains("beside") && s.starts_with("pass"))
        };
        // The one it was is tried first: a save takes out what this backup put there itself.
        let own =
            |o: &&crate::look::OpenVault| own(o) && !(barred(o) && self.tried.contains(&(v, o.id)));
        let free =
            |o: &&crate::look::OpenVault| of(&o.id).and_then(|s| s.1).is_none() && !barred(o);
        let n = a as usize >> 3;
        let at = if a.is_multiple_of(8) {
            n % look.open.len()
        } else if let Some(o) = look.open.iter().position(|o| own(&o)) {
            o
        } else {
            let free: Vec<usize> = (0..look.open.len())
                .filter(|&i| free(&&look.open[i]))
                .collect();
            if free.is_empty() {
                // None is left that the plan's vault may be: the person makes one.
                let id = 0x80 | (self.steps % 0x7f) as u8;
                let name = format!("new{}.kdbx", self.steps);
                let bytes = crate::truth::vault(&self.truth, &format!("New {id}"), id, &[]);
                self.sealed(&name, &bytes);
                self.m.act(Do::Bring(Text::of(&name), bytes));
                self.unlock(&name);
                return;
            } else {
                free[n % free.len()]
            }
        };
        if barred(&look.open[at]) {
            self.tried.push((v, look.open[at].id));
        }
        self.show_vault(look, at);
    }

    /// Vault `v` of the plan was locked without something, past the lock: where an older copy of it
    /// was locked over the good one, the good one is locked again, once for the plan as it is: its
    /// string cannot be told where the key came without its strings, and then the round fills the
    /// vault. False where that is not so.
    fn good_copy(&mut self, look: &Look, v: usize) -> bool {
        let Some(id) = self.numbers.get(&v).copied() else {
            return false;
        };
        // An older copy was locked over the good one, which is still at hand: that one again.
        if self.behind
            && let Some(plan) = self.flow_plan(look)
        {
            let once = (id, plan.text.clone());
            if self.locked_again.contains(&once) {
                self.did.insert("filled by the round after a good copy");
                return false;
            }
            let copies: Vec<Vec<u8>> = self
                .older
                .iter()
                .rev()
                .filter(|o| o.0 == id)
                .map(|o| o.1.clone())
                .collect();
            for bytes in copies {
                let Some((_, holds)) = self.file(&bytes) else {
                    continue;
                };
                // What its item named before the lock stays: such a copy is good.
                let strays = plan.strays(&self.truth, v, &holds);
                let named = self.named.get(&v).cloned().unwrap_or_default();
                if !plan.lacks(&self.truth, v, &holds).is_empty()
                    || strays.iter().any(|s| !named.contains(s))
                    || !self.still_there(&plan, (v, id), &holds).is_empty()
                {
                    continue;
                }
                if let Some(n) = look.open.iter().position(|o| o.id == id) {
                    self.apply(Step::LockOne(n as u32), look);
                }
                let name = format!("good{}.kdbx", self.steps);
                self.m.act(Do::Bring(Text::of(&name), bytes));
                self.unlock(&name);
                let look = self.m.look();
                if let Some(n) = look.open.iter().position(|o| o.id == id) {
                    self.apply(Step::LockOne(n as u32), &look);
                }
                self.locked_again.insert(once);
                return true;
            }
        }
        false
    }

    /// The round past the lock that fills a vault again: the plan's vaults unlocked, **Copy the
    /// key**, its question answered, what stopped it put right, and the lock.
    fn round(&mut self, look: &Look) {
        let Some(flow) = &look.flow else { return };
        self.pull_stick();
        for &v in &flow.to_make {
            self.make_vault(v);
        }
        for (v, id) in self.numbers.clone() {
            let shut = !look.open.iter().any(|o| o.id == id);
            if shut
                && self.past.sparing
                && flow.step == FlowStep::Vaults
                && flow.needed.contains(&v)
            {
                self.unlock_on_the_card(v);
            } else if shut
                && !self.past.sparing
                && let Some(name) = self.newest.get(&id).cloned()
            {
                self.unlock(&name);
            }
        }
        self.m.area(AreaMsg::Show(Page::BackupFlow));
        self.m.area(AreaMsg::BackupFlow(FlowMsg::Forward));
        if flow.step != FlowStep::Make {
            return;
        }
        let asks = |m: &mut Model| m.m.look().flow.is_some_and(|f| f.asks);
        if asks(self) {
            let save = faraday_backup_flow::Own::Keep(faraday_backup_flow::KeepPress::Save);
            self.m.area(AreaMsg::BackupFlow(FlowMsg::Own(save)));
        }
        let Some(flow) = self.m.look().flow else {
            return;
        };
        self.filled |= flow.step == FlowStep::Lock;
        let Some(why) = flow.stopped else { return };
        // What the card asks for is typed from the papers the plan was made of.
        if !matches!(why, CopyStop::Another(..)) && self.bundle != self.flow_bundle {
            self.other_bundle();
        }
        match why {
            // The key from its copy on paper, with its strings.
            CopyStop::OnPaper(i)
            | CopyStop::NotHere(Part::Passphrase(i) | Part::String(i, _))
            | CopyStop::Unread(Part::Passphrase(i) | Part::String(i, _), _) => {
                let Some(&n) = self.flow_order.get(i) else {
                    return;
                };
                if self.string_typed(n) {
                    return;
                }
                let fp = self.truth.seeds[n].fp;
                if let Some(k) = self.m.look().keys.iter().find(|k| k.fp == fp) {
                    self.m.act(Do::RemoveKey(k.id));
                }
                self.load(n, Come::Whole);
            }
            CopyStop::Taken(..) => self.strays_deleted(),
            CopyStop::NoDescription | CopyStop::NoPlan(_) => self.load_wallet(),
            // Nothing else here holds it: every key from its papers.
            CopyStop::Stays(..) => {
                for n in 0..self.truth.seeds.len() {
                    let fp = self.truth.seeds[n].fp;
                    let whole = |k: &crate::look::Key| k.fp == fp && k.pass;
                    let bare = self.truth.seeds[n].pass.is_empty();
                    let keys = self.m.look().keys;
                    if keys.iter().any(|k| whole(k) || bare && k.fp == fp) {
                        continue;
                    }
                    if let Some(k) = keys.iter().find(|k| k.fp == fp) {
                        self.m.act(Do::RemoveKey(k.id));
                    }
                    self.load(n, Come::Whole);
                }
            }
            CopyStop::Another(..) => self.right_string(),
            _ => {}
        }
    }

    /// **Open {file}** on vault `v`'s row of the Vaults card, its passphrase and **Unlock {file}**: an
    /// unlock there loads none of the vault's keys, where one from Files does.
    fn unlock_on_the_card(&mut self, v: usize) {
        let own = |m| AreaMsg::BackupFlow(FlowMsg::Own(m));
        self.m.area(AreaMsg::Show(Page::BackupFlow));
        self.m.area(own(faraday_backup_flow::Own::Open(v)));
        for ch in read::PASS.chars() {
            let typed = Typed {
                key: Key::Char(ch),
                by: KeyBy::Hardware,
            };
            self.m.area(own(faraday_backup_flow::Own::Key(typed)));
        }
        self.m.area(own(faraday_backup_flow::Own::Unlock(v)));
        self.did.insert("unlocked on the card");
    }

    /// **Make {vault}** on vault `v`'s row: Make a new vault makes it, and it is unlocked once.
    fn make_vault(&mut self, v: usize) {
        self.m.area(AreaMsg::Show(Page::BackupFlow));
        let make = faraday_backup_flow::Own::Create(v);
        self.m.area(AreaMsg::BackupFlow(FlowMsg::Own(make)));
        let id = 0x80 | (self.steps % 0x7f) as u8;
        let name = format!("made{}.kdbx", self.steps);
        let bytes = truth::vault(&self.truth, &format!("New {id}"), id, &[]);
        self.sealed(&name, &bytes);
        self.m.act(Do::Bring(Text::of(&name), bytes.clone()));
        let files = self.m.look().files;
        let Some(file) = files.iter().find(|f| f.1 == name) else {
            return;
        };
        let made = faraday_vault_list::Made {
            name: Text::of(&name),
            file: file.0,
            id: [id; 16],
            sha: faraday_crypto::sha256(&bytes),
            parts: None,
        };
        self.m
            .send(Addr::Vaults(faraday_vaults::Msg::Made(Box::new(made))));
        self.unlock(&name);
        let look = self.m.look();
        if look.flow.is_some_and(|f| f.vaults.iter().any(|x| x.0 == v)) {
            self.did.insert("made a vault");
        }
        let look = self.m.look();
        self.vaults_of(&look);
    }

    /// The card's way back for the string it lacks: where Add a key is asked for that string alone,
    /// it is typed from its paper, with the set's others after it. False where the card asks for the
    /// key, or that paper is lost.
    fn string_typed(&mut self, n: usize) -> bool {
        let _ = root::take_asked();
        let way = faraday_backup_flow::Own::FromCopy;
        self.m.area(AreaMsg::BackupFlow(FlowMsg::Own(way)));
        let Some(wanted) = root::take_asked() else {
            return false;
        };
        let at = |s: &String| s.as_bytes().get(8).map(u8::to_ascii_lowercase);
        let mut papers = self.truth.seeds[n].strings.clone();
        if self.lost && n == 0 {
            papers.truncate(2);
        }
        let Some(asked) = papers.iter().position(|s| at(s) == Some(wanted.index)) else {
            return false;
        };
        papers.swap(0, asked);
        self.m.act(Do::TakeString(session::TakeString {
            wanted,
            strings: papers.iter().map(|s| SecretText::of(s)).collect(),
        }));
        true
    }

    /// The vault holds another string than the key's: the person has the plan's papers, by which the
    /// one that is not theirs is taken out of the vault, or the key comes from them again.
    fn right_string(&mut self) {
        if self.bundle != self.flow_bundle {
            self.other_bundle();
            let fp = self.truth.seeds[0].fp;
            let keys = self.m.look().keys;
            if let Some(k) = keys.iter().find(|k| k.fp == fp) {
                self.m.act(Do::RemoveKey(k.id));
            }
            self.load(0, Come::Whole);
            return;
        }
        let look = self.m.look();
        let seed = &self.truth.seeds[0];
        let fp = seed.fp;
        let wrong = |k: &Kept| matches!(k, Kept::String(s) if seed.old.contains(s));
        let of = |o: &crate::look::OpenVault| self.numbers.values().any(|id| *id == o.id);
        let found = look.open.iter().filter(|o| of(o)).find_map(|o| {
            let n = o.holds.iter().position(wrong)?;
            Some((o.at, o.places[n]))
        });
        if let Some((at, n)) = found {
            self.contents(at, faraday_vault_contents::Edit::Delete(n));
        } else if let Some(k) = look.keys.iter().find(|k| k.fp == fp) {
            self.m.act(Do::RemoveKey(k.id));
            self.load(0, Come::Whole);
        }
    }

    /// What another vault of the plan is to hold is deleted from each open vault of it.
    fn strays_deleted(&mut self) {
        let look = self.m.look();
        let Some(plan) = self.flow_plan(&look) else {
            return;
        };
        for (&v, id) in &self.numbers.clone() {
            let Some(o) = look.open.iter().find(|o| o.id == *id) else {
                continue;
            };
            let count = |holds: &[Kept]| {
                let strays = plan.strays(&self.truth, v, holds).len();
                (strays, plan.lacks(&self.truth, v, holds).len())
            };
            let now = count(&o.holds);
            let stray = (0..o.holds.len()).find(|&n| {
                let mut left = o.holds.clone();
                left.remove(n);
                let then = count(&left);
                then.0 < now.0 && then.1 <= now.1
            });
            if let Some(n) = stray {
                let edit = faraday_vault_contents::Edit::Delete(o.places[n]);
                self.contents(o.at, edit);
            }
        }
    }

    /// Save into said a string is to be typed in its item first: the person does, or brings it from
    /// the other vault that holds it where its paper is lost. Read off what Back up lists, as its
    /// line waits behind others on a clock that stands still.
    fn asked_to_type(&mut self) {
        let first = self.m.look().said.to_type.first().copied();
        if let Some((i, j)) = first {
            if self.lost_string_brought(i, j) {
                return;
            }
            // That one alone, and where it is still asked for every string of the set.
            self.type_of(i, Some(j), false);
            if self.m.look().said.to_type.contains(&(i, j)) && self.steps % 2 == 1 && !self.sparing
            {
                self.type_strings(i);
            }
        }
    }

    /// Save into the vault on show, and its questions: what the seeds' records keep, and whether to
    /// replace strings (`replace`).
    fn save_into(&mut self, replace: bool) {
        self.m.area(AreaMsg::Backup(FlowMsg::Forward));
        if self.m.look().said.asks {
            self.m.area(back(Own::Keep(KeepPress::Save)));
        }
        if self.m.look().said.replaces {
            self.m.area(back(Own::Replace(replace)));
        }
    }

    /// The backup flow past its lock: the next stick put in and written.
    fn flow_on(&mut self, look: &Look) {
        let Some(flow) = &look.flow else { return };
        // A stick to write again is the one it was; a new one of the plan is one not used yet.
        match flow.sticks.iter().position(Option::is_none) {
            Some(at) => {
                let target = flow.targets[at];
                let known = self.used.iter().find(|u| u.0 == target).map(|u| u.1);
                let n = known.unwrap_or(self.used.len() % STICKS.len());
                if known.is_none() {
                    self.used.push((target, n));
                }
                if self.stick != Some(n) {
                    self.put_stick(n);
                }
            }
            None => self.pull_stick(),
        }
        self.m.area(AreaMsg::Show(Page::BackupFlow));
        self.m.area(AreaMsg::BackupFlow(FlowMsg::Forward));
        self.m.stick_settles();
    }

    /// Rule 5: every key loaded, every vault unlocked, and what is offered pressed until the
    /// backup is done.
    pub fn finish(&mut self) {
        let mut same = 0;
        let mut last = String::new();
        // In every other run a vault is locked by itself once only the sticks are left: unlocked
        // again it holds the same, and the lock is to write its file all the same.
        let mut alone = self.steps % 2 == 1;
        for turn in 0..160u32 {
            let look = self.m.look();
            if look.flow.as_ref().is_some_and(|f| f.step == FlowStep::Done) {
                self.finished = true;
                return;
            }
            let all_done = !look.said.rows.is_empty() && look.said.rows.iter().all(|r| r.1);
            if look.said.begun && !look.said.planning && all_done && look.flow.is_none() {
                // A plan with no stick to write ends on its checklist.
                self.finished = true;
                return;
            }
            if going(&look) && !self.past.steps.is_empty() {
                if self.past.after == 0 {
                    for step in core::mem::take(&mut self.past.steps) {
                        self.step(step);
                    }
                    continue;
                }
                self.past.after -= 1;
            }
            let now = format!(
                "{:?} {:?} {:?}",
                look.said.rows,
                look.flow.as_ref().map(|f| (f.step, f.sticks.len())),
                look.flow
                    .as_ref()
                    .map(|f| f.sticks.iter().filter(|s| s.is_some()).count())
            );
            same = if now == last { same + 1 } else { 0 };
            last = now;
            // As the person has it: with its passphrase, and from its strings where its bytes alone
            // got the backup nowhere.
            let whole = |seed: &truth::Seed, k: &crate::look::Key| {
                k.fp == seed.fp && (k.pass || seed.pass.is_empty()) && (k.placed || same < 4)
            };
            let seeds = self.truth.seeds.iter().enumerate();
            let lacking: Vec<usize> = seeds
                .filter(|(_, seed)| !look.keys.iter().any(|k| whole(seed, k)))
                .map(|(i, _)| i)
                .collect();
            if !lacking.is_empty() && self.stick.is_some() {
                // No key is typed with a stick in.
                self.step(Step::StickOut);
            }
            for i in lacking {
                let fp = self.truth.seeds[i].fp;
                let keys = self.m.look().keys;
                if let Some(n) = keys.iter().position(|k| k.fp == fp) {
                    self.step(Step::Remove(n as u32));
                }
                // Come as a person has it: from two strings, a codex32 seed.
                let (n, of) = (
                    [3, 4, 5, 0][self.steps % 4] << 8,
                    self.truth.seeds.len() as u32,
                );
                self.step(Step::Load(n + (of - n % of) % of + i as u32));
            }
            let left = look.said.rows.iter().filter(|r| !r.1);
            let ready = look.said.begun && !look.said.planning && !look.said.past_lock;
            if ready && !alone && left.map(|r| r.0).eq([Item::Sticks]) {
                alone = true;
                for n in 0..look.open.len() {
                    self.step(Step::LockOne(n as u32));
                }
                continue;
            }
            let past = going(&look);
            // One time in three the key comes from the other bundle there; the sticks are then gone on
            // with beside the one the lock was made with.
            let other = !self.othered && self.steps % 3 == 1;
            if past && (other || self.bundle != self.flow_bundle) && self.truth.kind.has_strings() {
                self.othered = true;
                if self.stick.is_some() {
                    self.step(Step::StickOut);
                }
                self.step(Step::Other(768));
                continue;
            }
            if past && !self.older_last && self.steps.is_multiple_of(3) {
                self.older_last = true;
                // Put right by hand one time in two, else by the round.
                self.behind = self.steps.is_multiple_of(2);
                self.step(Step::Behind(turn));
                continue;
            }
            let open = look.open.len();
            for n in 0..self.newest.len().saturating_sub(open) {
                self.step(Step::Unlock(n as u32));
            }
            if same >= 14 {
                let row = look.said.rows.iter().find(|r| !r.1).map(|r| r.0);
                let row = row.map(|r| format!("{r:?}"));
                let row = row.unwrap_or_else(|| "the board".into());
                let row = row.split('(').next().unwrap_or_default().to_string();
                let line = self.told.last().cloned().unwrap_or_default();
                let flow = look.flow.as_ref().map(|f| f.step);
                let why = match &look.said.onward {
                    faraday_kernel::Onward::Hidden => "nothing to press".to_string(),
                    faraday_kernel::Onward::Ready => "a press offered".to_string(),
                    faraday_kernel::Onward::Refused(r) => {
                        format!("refused {:?}", std::mem::discriminant(r))
                    }
                };
                self.fault(5, format!("stuck at {row}, flow {flow:?}, {why}: {line}"));
                return;
            }
            self.to_flow = same >= 4;
            // Refused where it stands: the board again, its checklist made again, and in the end
            // a ready plan.
            if same == 5 || same == 10 {
                self.step(Step::Change);
            }
            if same == 7 && look.said.planning {
                self.step(Step::AllOnPaper);
            }
            if same == 8 && look.said.planning {
                let empty = look.said.answers.empty_vault();
                if self.readied {
                    // A ready plan places words, which a seed in strings has none of: Back up is
                    // begun again. Only there: it drops what was typed, and a run that needs that
                    // to go on is stuck.
                    self.step(Step::Begin);
                } else if !self.truth.kind.has_strings() {
                    self.step(Step::Ready(turn));
                } else if let Some(v) = empty {
                    self.step(Step::DropVault(v as u32));
                }
            }
            // Never the odd vault, so each free one in turn.
            self.step(Step::Next((turn << 3) | 1));
        }
        self.fault(5, "no end in 160 presses".into());
    }

    /// The lines the app told.
    pub fn told(&self) -> &[String] {
        &self.told
    }

    /// What stands.
    pub fn look(&mut self) -> Look {
        self.m.look()
    }

    /// What the vault with this file name holds in its newest file, or open.
    pub fn holds(&self, vault: &str) -> &[Kept] {
        let id = self.newest.iter().find(|(_, name)| *name == vault);
        id.and_then(|(id, _)| self.closed.get(id))
            .map_or(&[], Vec::as_slice)
    }

    /// What the item of vault `v` of the plan names beside the plan.
    pub fn named(&self, v: usize) -> &[String] {
        self.named.get(&v).map_or(&[], Vec::as_slice)
    }

    /// Runs `steps`, then to the end.
    pub fn run(setup: &Setup, steps: &[Step], trace: bool) -> Model {
        let mut model = Model::start(setup);
        if trace {
            model.trace = Some(Vec::new());
        }
        for &s in steps {
            model.step(s);
        }
        model.finish();
        model
    }
}

/// What `holds` is, for a trace.
fn kinds(holds: &[Kept]) -> String {
    let one = |k: &Kept| match k {
        Kept::Key { words, pass, .. } => {
            let first = words.as_deref().and_then(|w| w.split(' ').next());
            format!(
                "key {}{}",
                first.unwrap_or("?"),
                if pass.is_some() { "+pass" } else { "" }
            )
        }
        Kept::Pass(_) => "pass".into(),
        Kept::String(s) => format!("string {}", &s[..9]),
        Kept::Wallet(d) => format!("wallet {}", &d[d.len() - 8..]),
        Kept::Share(s) => format!("share {}", s.len()),
        Kept::Plan(p) => {
            let sha = faraday_crypto::sha256(crate::plan::bare(p).as_bytes());
            format!("plan {:02x}{:02x}", sha[0], sha[1])
        }
    };
    holds.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// A wallet's backup flow is under way in `look`.
fn going(look: &Look) -> bool {
    let flow = look.flow.as_ref();
    flow.is_some_and(|f| f.step != FlowStep::Done)
}

/// The chip in a vault that the numbers `(a, z)` pick, and with `to` the vault it goes to, where the
/// plan has another: a passphrase, a string or a share before a seed, three times in four.
fn moved_chip(
    placed: &[Chip],
    zones: &[Zone],
    (a, z): (u32, u32),
    to: bool,
) -> (Option<(Thing, Zone)>, Option<Zone>) {
    let vault = |z: &Zone| match z {
        Zone::Vault(_, _, v) => Some(*v),
        _ => None,
    };
    let of = |parts: bool| {
        let all = placed.iter().filter_map(move |c| match *c {
            Chip::Placed(zone @ Zone::Vault(..), thing) => Some((thing, zone)),
            _ => None,
        });
        all.filter(move |(t, _)| match t {
            Thing::Pass(_) | Thing::String(..) | Thing::Share(_) => parts,
            Thing::Seed(_) => !parts,
            _ => false,
        })
        .collect::<Vec<_>>()
    };
    let (parts, seeds) = (of(true), of(false));
    let first = if parts.is_empty() || a.is_multiple_of(4) && !seeds.is_empty() {
        seeds
    } else {
        parts
    };
    let one = (!first.is_empty()).then(|| first[(a as usize >> 2) % first.len()]);
    let others: Vec<Zone> = zones
        .iter()
        .copied()
        .filter(|z| to && one.is_some_and(|(_, from)| vault(z) != vault(&from)))
        .collect();
    let other = (!others.is_empty()).then(|| others[z as usize % others.len()]);
    (one, other)
}

/// The presses that move `thing` from one zone to another: from the list with no `from`, and off with
/// no `to`.
fn moves(thing: Thing, from: Option<Zone>, to: Option<Zone>) -> Vec<BoardPress> {
    match (from, to) {
        (Some(from), Some(to)) => vec![
            BoardPress::Menu(Chip::Placed(from, thing)),
            BoardPress::MenuVerb(Verb::Move),
            BoardPress::MenuTo(to),
        ],
        (Some(from), None) => vec![BoardPress::Off(from, thing)],
        (None, Some(to)) => vec![BoardPress::Menu(Chip::List(thing)), BoardPress::MenuTo(to)],
        (None, None) => Vec::new(),
    }
}
