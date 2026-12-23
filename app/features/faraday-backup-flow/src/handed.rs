//! Back up's **Lock and write** (`docs/BACKUP-FLOW.md` §10.2, §4.5): the wallet's checklist (its
//! shape, the answers, what the person marked done and the keys held for the backup) is handed to
//! a backup flow of the wallet, which the lock carries (`backup_flow.kept`, spec 05 §7.4) and
//! which comes back on its Write card. Nothing secret is handed: fingerprints, the wallet's id and
//! checksum, the plan's answers and the marks.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletId;
use faraday_crypto::work::Compute;
use faraday_kernel::Public;
use faraday_plan::{Answers, At, Item, Mapped, Shape, Spot, What};
use faraday_text::{Text, text};

use crate::flow::BackupFlow;
use crate::kind::{Kind, Step};
use crate::plan::{Plan, PublicOn, Target, VaultPlan, stick_target};
use crate::sticks::Problem;
use crate::wallet::{SeedKept, ShapeKept, WalletPart, sealed_marks};
use crate::wallet_edit::has_pieces;

/// The plan of a wallet's backup past its lock, as its flow keeps it (`Out::PlanNow`): public
/// values only.
pub struct PlanNow {
    /// The wallet's descriptor checksum.
    pub checksum: Text,
    /// What the plan is for: each seed with whether it was here and has a passphrase.
    pub shape: Shape,
    /// The plan's answers.
    pub answers: Answers,
}

/// The wallet's checklist as Back up hands it over at its Lock and write.
pub struct Handed {
    /// What the plan is for.
    pub shape: Shape,
    /// The plan's answers.
    pub answers: Answers,
    /// The wallet's descriptor checksum.
    pub checksum: Text,
    /// The wallet's id.
    pub id: WalletId,
    /// What tells the wallet in any order of its keys (`faraday_kernel::vaults::wallet_same`).
    pub same: Text,
    /// The wallet's name.
    pub name: Text,
    /// The keys the session holds for their backup, of this wallet's seeds kept on a stick.
    pub held: Vec<Fingerprint>,
    /// Each seed of the shape without its passphrase, by its number: the fingerprint of its words
    /// alone, else the seed's name.
    pub base: Vec<Text>,
    /// The digest of each share of the description, by its number, where a vault keeps one
    /// (`faraday_kernel::vaults::share_digest`).
    pub shares: Vec<Option<Text>>,
    /// The open vault each vault of the plan is.
    pub opens: Vec<HandedVault>,
    /// The plan's public files and sheets, each in the Outbox: its name and its SHA-256.
    pub public: Vec<(Text, [u8; 32])>,
    /// The names of the seeds' files the stick of files keeps, each in the Outbox as a secret.
    pub seed_files: Vec<Text>,
    /// The files made for the sticks at places, each in the Outbox.
    pub stick_files: Vec<faraday_present::wallet_files::StickFile>,
    /// What the person marked done on the checklist.
    pub marks: Marked,
}

/// The open vault that is one of the plan's, which the lock seals: public facts only.
pub struct HandedVault {
    /// The plan's vault.
    pub number: usize,
    /// Its identifier.
    pub id: [u8; 32],
    /// The file it was opened from.
    pub file: Text,
    /// What it held before the backup first saved into it.
    pub before: Vec<Text>,
    /// The keys, by fingerprint, another wallet's record in it names.
    pub others: Vec<Text>,
}

impl core::fmt::Debug for Handed {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct(stringify!(Handed))
            .field("name", &self.name)
            .field("marks", &self.marks)
            .finish_non_exhaustive()
    }
}

/// What the person marked done on a wallet's checklist, which the lock keeps so that the unlock
/// after it leaves those items done (§10.2): the presses, each seed's checks, the vaults saved.
#[derive(Public, Default, PartialEq, Eq)]
pub struct Marked {
    /// The blank templates are printed.
    pub printed: bool,
    /// The descriptor was shown as a code.
    pub shown: bool,
    /// One envelope per place is ready.
    pub envelopes: bool,
    /// The seeds whose words were typed back and matched.
    pub typed: Vec<usize>,
    /// The seeds whose SeedQR was scanned and matched.
    pub scanned: Vec<usize>,
    /// The seeds whose passphrase on paper was checked.
    pub phrased: Vec<usize>,
    /// The seeds whose Krux code was checked.
    pub kef: Vec<usize>,
    /// Each Seed XOR part typed back: the seed and the part.
    pub parts: Vec<(usize, usize)>,
    /// The items whose files were in the Outbox at the lock, kept for the sticks: the wallet's
    /// sheets, the public files, the seeds' files.
    pub files: Vec<Item>,
}

/// The items done by their files, in the order a kept line marks them.
const FILE_ITEMS: [Item; 3] = [Item::Sheets, Item::PublicFiles, Item::SeedFiles];

fn nums(l: &[usize]) -> Text {
    let items: Vec<Text> = l.iter().map(|n| text!("{n}")).collect();
    Text::joined(&items, ",")
}

fn pairs(l: &[(usize, usize)]) -> Text {
    let items: Vec<Text> = l.iter().map(|(a, b)| text!("{a}.{b}")).collect();
    Text::joined(&items, ",")
}

fn read_nums(s: &str) -> Option<Vec<usize>> {
    s.split(',')
        .filter(|x| !x.is_empty())
        .map(|x| x.parse().ok())
        .collect()
}

fn read_pairs(s: &str) -> Option<Vec<(usize, usize)>> {
    s.split(',')
        .filter(|x| !x.is_empty())
        .map(|x| {
            let (a, b) = x.split_once('.')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .collect()
}

impl Marked {
    /// The kept line's fields, after its `wmarks` tag.
    pub(crate) fn encode(&self) -> Text {
        text!(
            "{}{}{}\t{}\t{}\t{}\t{}\t{}\t{}",
            u8::from(self.printed),
            u8::from(self.shown),
            u8::from(self.envelopes),
            &*nums(&self.typed),
            &*nums(&self.scanned),
            &*nums(&self.phrased),
            &*nums(&self.kef),
            &*pairs(&self.parts),
            &*FILE_ITEMS
                .iter()
                .map(|i| if self.files.contains(i) { '1' } else { '0' })
                .collect::<Text>()
        )
    }

    /// The marks a kept line's fields hold; `None` for fields that do not read.
    pub(crate) fn read(f: &[&str]) -> Option<Marked> {
        let [presses, typed, scanned, phrased, kef, parts, files] = *f else {
            return None;
        };
        let files = files.as_bytes();
        if files.len() != FILE_ITEMS.len() || files.iter().any(|b| !matches!(b, b'0' | b'1')) {
            return None;
        }
        let p = presses.as_bytes();
        if p.len() != 3 || p.iter().any(|b| !matches!(b, b'0' | b'1')) {
            return None;
        }
        Some(Marked {
            printed: p[0] == b'1',
            shown: p[1] == b'1',
            envelopes: p[2] == b'1',
            typed: read_nums(typed)?,
            scanned: read_nums(scanned)?,
            phrased: read_nums(phrased)?,
            kef: read_nums(kef)?,
            parts: read_pairs(parts)?,
            files: FILE_ITEMS
                .iter()
                .zip(files)
                .filter(|(_, b)| **b == b'1')
                .map(|(i, _)| *i)
                .collect(),
        })
    }
}

/// A secret's file: a seed's words or SeedQR, or a codex32 string, as a file.
fn is_secret_file(w: What) -> bool {
    w.seed_stick_file_seed().is_some()
        || matches!(w, What::Written(c)
            if c.form == faraday_plan::KeyForm::Codex32 && c.medium == faraday_plan::Medium::File)
}

/// The stick of place `p` that carries the public files: its first that keeps no secret file.
fn public_stick_at(sticks: &[Spot], p: usize) -> Option<Target> {
    (0..faraday_plan::sticks_at(sticks, p))
        .filter(|&k| {
            !faraday_plan::holds_at(sticks, At::Stick(p, k))
                .into_iter()
                .any(is_secret_file)
        })
        .filter_map(|k| stick_target(sticks, p, k))
        .min_by_key(|t| t.key())
}

/// The flow's plan that a wallet's map `m` draws (`main`'s `plan_of_on`): each place's sticks by
/// their first vault, the vaults a stick carries beside it, the places with a stick of files, and
/// which stick carries the public files (`main`'s `public_stick_at` and `public_clash`): never
/// one with a secret file (§10.2), so a plan handed over at Lock and write is one its Write can
/// write; where neither the wallet's place nor the stick of files has a clean stick, a stick of
/// public files of its own.
pub(crate) fn plan_of(a: &Answers, m: &Mapped) -> Plan {
    let sticks = &m.map;
    let mut places: Vec<(usize, Vec<usize>)> = Vec::new();
    let mut place_files: Vec<usize> = Vec::new();
    let mut nv = 0usize;
    let mut joined: Vec<(usize, usize, usize)> = Vec::new();
    let mut with_wallet: Option<usize> = None;
    for s in &m.places {
        match s.at {
            At::Place(p) => {
                let mut vs: Vec<usize> = Vec::new();
                for k in 0..faraday_plan::sticks_at(sticks, p) {
                    let on = faraday_plan::stick_vaults(sticks, p, k);
                    match on.split_first() {
                        Some((&v, rest)) => {
                            vs.push(v);
                            joined.extend(rest.iter().map(|&u| (p, vs.len() - 1, u)));
                            nv = nv.max(on.iter().map(|u| u + 1).max().unwrap_or(0));
                        }
                        None => place_files.push(p),
                    }
                }
                nv = nv.max(vs.iter().map(|v| v + 1).max().unwrap_or(0));
                if !vs.is_empty()
                    && with_wallet.is_none()
                    && s.holds.iter().any(|(w, _)| *w == What::Wallet)
                {
                    with_wallet = Some(p);
                }
                places.push((p, vs));
            }
            At::Vault(v) => nv = nv.max(v + 1),
            _ => {}
        }
    }
    places.sort_by_key(|(p, _)| *p);
    let places: Vec<Vec<usize>> = places.into_iter().map(|(_, v)| v).collect();
    let files_spot = m.places.iter().find(|s| s.at == At::Files);
    // Any secret file on the stick of files (a seed's words or SeedQR, a passphrase's file, a
    // codex32 string): the stick of files is written, and never carries the public files.
    let secret_files = files_spot.is_some_and(|s| s.holds.iter().any(|(w, _)| is_secret_file(*w)));
    let wallet_files = files_spot.is_some_and(|s| s.holds.iter().any(|(w, _)| *w == What::Wallet));
    let public_any = faraday_plan::public_stick_on(a, m);
    let clean_stick = with_wallet.and_then(|p| public_stick_at(sticks, p).map(|t| (p, t)));
    let (public_on, public_at, public_stick) = match clean_stick {
        Some((p, t)) if public_any => (PublicOn::Place, p, Some(t)),
        _ if wallet_files && !secret_files => (PublicOn::Files, 0, None),
        _ => (PublicOn::Own, 0, None),
    };
    Plan {
        places,
        vaults: vec![VaultPlan::default(); nv],
        together: Vec::new(),
        joined,
        public_at,
        files: secret_files || (public_on == PublicOn::Files && public_any),
        public: public_on == PublicOn::Own && public_any,
        place_files,
        public_on,
        public_stick,
    }
}

impl BackupFlow {
    /// Whether this flow is a backup of the wallet `same` names, in whatever order its description
    /// writes the keys (`faraday_kernel::vaults::wallet_same`), or of the one with this checksum.
    fn of_wallet(&self, checksum: &str, same: &str) -> bool {
        let is = |kept: &Option<Text>, t: &str| kept.as_ref().is_some_and(|k| k.as_str() == t);
        let part = self.wallet.as_ref().filter(|_| self.kind.is_wallet());
        part.is_some_and(|w| is(&w.checksum, checksum) || is(&w.same, same))
    }

    /// A backup of this wallet is past its lock and not done (`main`'s `backup_locked_flow`): every
    /// stick written included, until Done is pressed, and a change of its plan under way. One still
    /// on Lock was never locked, or its lock was stopped, and takes a new Lock and write; but one
    /// whose round filled a vault is on Lock past an earlier one.
    fn past_lock(&self) -> bool {
        let first = self.step == Step::Lock && self.live.unsealed.is_empty();
        self.made && !first && self.step != Step::Done
    }

    /// What the person marked done on the checklist of the wallet with this checksum, or whose
    /// description writes the same keys in another order (`same`), where its flow (this one or one
    /// beside it) is past its lock (§10.2). The marks go by the seeds' numbers, so with the keys in
    /// another order there are none. No vault is among them: its item is done by what the vault
    /// holds, once it is unlocked.
    pub(crate) fn carried_marks(&self, checksum: &str, same: &str) -> Option<Marked> {
        let mut all = core::iter::once(self).chain(self.beside.iter());
        let flow = all.find(|f| f.of_wallet(checksum, same) && f.past_lock())?;
        let part = flow.wallet.as_ref()?;
        let in_order = part
            .checksum
            .as_ref()
            .is_some_and(|c| c.as_str() == checksum);
        Some(if in_order {
            part.marks.clone()
        } else {
            Marked::default()
        })
    }

    /// A finished backup, this one or one beside it, is of the wallet of this checksum.
    pub(crate) fn finished(&self, checksum: &str) -> bool {
        let mut all = core::iter::once(self).chain(&self.beside);
        let its = |f: &BackupFlow| f.wallet.as_ref().and_then(|w| w.checksum.clone());
        all.any(|f| f.step == Step::Done && its(f).is_some_and(|c| *c == *checksum))
    }

    /// The backup past its lock, this one or one beside it, of the wallet whose description has this
    /// checksum: its seeds are numbered as the plan numbers them, and not in another order.
    pub(crate) fn flow_past_lock(&mut self, checksum: &str) -> Option<&mut BackupFlow> {
        if self.locked_as(checksum) {
            return Some(self);
        }
        self.beside.iter_mut().find(|f| f.locked_as(checksum))
    }

    /// Whether this is a wallet's backup past its lock, whose description has this checksum.
    fn locked_as(&self, checksum: &str) -> bool {
        let part = self.wallet.as_ref();
        let same = part.and_then(|w| w.checksum.as_ref()).map(Text::as_str) == Some(checksum);
        same && self.kind.is_wallet() && self.past_lock()
    }

    /// The wallet's plan as it is now, told to Back up.
    pub(crate) fn plan_now(&self, checksum: &Text) -> Option<crate::Out> {
        let part = self.wallet.as_ref()?;
        Some(crate::Out::PlanNow(Box::new(PlanNow {
            checksum: checksum.clone(),
            shape: part.shape.shape(),
            answers: part.answers()?,
        })))
    }

    /// How many keys the plan leaves off each split sheet, where the flow of the wallet with this
    /// checksum (this one or one beside it) is past its lock: its Public files makes the plan's own
    /// sheets again (`main`'s `public_inputs`).
    #[must_use]
    pub fn plan_omits(&self, checksum: &str) -> Option<usize> {
        core::iter::once(self)
            .chain(self.beside.iter())
            .find(|f| f.locked_as(checksum))
            .and_then(|f| Some(f.wallet.as_ref()?.answers()?.omit))
    }

    /// The wallet's own Public files made file `name` again, with this SHA-256, from the plan's
    /// answers: past the lock it is the plan's file from now on, where the plan has one of the name.
    pub(crate) fn public_made(&mut self, checksum: &str, name: &Text, sha: [u8; 32]) {
        let flow = self.flow_past_lock(checksum);
        let Some(flow) = flow.filter(|f| f.public_sha(name).is_some()) else {
            return;
        };
        if let Some(part) = &mut flow.wallet {
            for (_, handed) in part.public.iter_mut().filter(|(n, _)| n == name) {
                *handed = sha;
            }
            for file in part.stick.iter_mut().filter(|f| f.name == *name) {
                file.sha = Some(sha);
            }
        }
        if matches!(&flow.live.problem, Some(Problem::Replaced(n) | Problem::FileGone(n)) if n == name)
        {
            flow.live.problem = None;
        }
    }

    /// Costs a map of the wallet's plan. Back up's Lock and write: the wallet's flow (the one in
    /// progress, else a new one in place of one done) takes the checklist, its plan drawn from
    /// the answers and every vault of the plan holding what Save into put there, and stands
    /// shown on its Lock step, for the lock that follows at once. A backup of the wallet past
    /// its lock keeps its plan: nothing is taken, and `false` says so (BACKUP-FLOW §15.8).
    pub(crate) fn take_wallet(&mut self, h: Handed, c: &Compute) -> bool {
        let (checksum, same) = (h.checksum.clone(), h.same.clone());
        let all = core::iter::once(&*self).chain(self.beside.iter());
        if all
            .filter(|f| f.of_wallet(&checksum, &same))
            .any(BackupFlow::past_lock)
        {
            return false;
        }
        // The wallet's own flow comes to the front; a done one is dropped, as a new backup writes
        // everything its plan names.
        self.beside
            .retain(|f| !(f.of_wallet(&checksum, &same) && f.step == Step::Done));
        if !self.of_wallet(&checksum, &same) {
            let fresh = match self
                .beside
                .iter()
                .position(|f| f.of_wallet(&checksum, &same))
            {
                Some(at) => self.beside.remove(at),
                None => BackupFlow::new(Kind::Wallet),
            };
            let mut shown = core::mem::replace(self, fresh);
            self.beside = core::mem::take(&mut shown.beside);
            self.holds = core::mem::take(&mut shown.holds);
            if faraday_kernel::StepFlow::begun(&shown) {
                shown.on_screen = false;
                self.beside.push(shown);
            }
        } else if self.step == Step::Done {
            let beside = core::mem::take(&mut self.beside);
            let holds = core::mem::take(&mut self.holds);
            *self = BackupFlow::new(Kind::Wallet);
            self.beside = beside;
            self.holds = holds;
        }
        let m = Mapped::of(c, &h.shape, &h.answers);
        let mut plan = plan_of(&h.answers, &m);
        // What the flow knows of each vault (its file, its salt) stays.
        for (v, vp) in plan.vaults.iter_mut().enumerate() {
            if let Some(old) = self.plan.vaults.get(v) {
                *vp = old.clone();
            }
        }
        for o in &h.opens {
            if let Some(vp) = plan.vaults.get_mut(o.number)
                && vp.salt != Some(o.id)
            {
                vp.existing = vp.salt.is_none();
                vp.salt = Some(o.id);
                vp.file = Some(o.file.clone());
            }
        }
        self.plan = plan;
        // The files of an earlier Lock and write that did not lock are not this one's.
        self.public.clear();
        self.slots.iter_mut().for_each(|s| s.files.clear());
        self.sync_slots();
        let public = h.public.iter().map(|(n, _)| n.clone()).collect();
        self.assign_files(&h.answers, &m, public, h.seed_files);
        self.assign_stick_files(&m, h.stick_files);
        let used = h.answers.vaults_made(&h.shape);
        let part = self.wallet.get_or_insert_with(WalletPart::blank);
        part.shape = ShapeKept {
            m: h.shape.m,
            keys: h.shape.keys,
            splits: h.shape.splits,
            vaults: h.shape.vaults,
            seed_alone_fails: h.shape.seed_alone_fails,
            text_files: h.shape.text_files,
            silent: h.shape.silent,
            seeds: h
                .shape
                .seeds
                .iter()
                .map(|s| SeedKept {
                    name: s.name.clone(),
                    here: s.here,
                    passphrase: s.passphrase,
                    shares: s.shares,
                    electrum: s.electrum,
                })
                .collect(),
        };
        part.answers = h.answers.to_text();
        part.checksum = Some(checksum.clone());
        part.id = Some(h.id.to_hex());
        part.same = Some(h.same);
        part.name = h.name.clone();
        for fp in &h.held {
            let t = Text::of(&fp.to_string());
            if !part.held.contains(&t) {
                part.held.push(t);
            }
        }
        part.base = h.base;
        part.shares = h.shares;
        part.lacks.clear();
        for o in h.opens {
            if !part.before.iter().any(|(id, _)| *id == o.id) {
                part.before.push((o.id, o.before));
            }
            part.others.retain(|(id, _)| *id != o.id);
            part.others.push((o.id, o.others));
        }
        part.pieces = has_pieces(&m);
        part.sealed = used
            .iter()
            .map(|&v| (v, sealed_marks(&m, &h.shape, &h.answers, v)))
            .collect();
        part.put.clear();
        part.marks = h.marks;
        part.public = h.public;
        self.owe(&h.shape, &h.answers, &m);
        self.subject = Some(crate::sticks::Subject {
            id: checksum,
            name: h.name,
        });
        self.made = true;
        self.made_in = used;
        self.adding = false;
        self.sealing.clear();
        self.step = Step::Lock;
        self.live.open = None;
        self.on_screen = true;
        true
    }
}
