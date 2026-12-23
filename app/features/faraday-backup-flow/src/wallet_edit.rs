//! A wallet's plan changed after its lock (`docs/BACKUP-FLOW.md` §15.8): only what goes into a vault
//! and where a vault's sticks are kept, each change tried on the plan first and taken whole or not
//! at all. A vault whose contents changed is one to fill, seal and write again, as one added.

use faraday_crypto::work::Compute;
use faraday_kernel::Public;
use faraday_kernel::vaults::Name;
use faraday_plan::text::{at_code, what_code};
use faraday_plan::{Answers, At, Mapped, Shape, What};
use faraday_text::{Text, text};

use crate::BackupFlow;
use crate::handed::plan_of;
use crate::kind::Step;
use crate::plan::VaultPlan;
use crate::wallet::{Mark, WalletPart, sealed_marks};

/// Why a change of the plan after the lock is not taken: nothing of the plan changes.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Stays {
    /// It changes files or paper, which stay as made.
    Files,
    /// It takes away a stick already written, or a vault from it.
    Written,
    /// A key not yet written would be kept on no stick, or a vault that exists would have none.
    KeyWaits,
    /// It takes out of this vault of the plan what the vault held before the backup.
    WasThere(usize),
    /// It takes out of this vault of the plan a key another wallet there uses.
    OtherWallet(usize),
    /// It takes a seed or its passphrase off the last place that keeps it.
    Nowhere,
    /// The backup is finished: its plan is what was written.
    Done,
}

/// Whether the plan `m` keeps any of the description, whole or a share, on paper or in a file.
pub(crate) fn has_pieces(m: &Mapped) -> bool {
    m.map.iter().any(|s| {
        s.holds.iter().any(|(w, _)| match s.at {
            At::Place(_) | At::Stick(..) => matches!(
                w,
                What::Sheet
                    | What::Share(_)
                    | What::WalletFile(_)
                    | What::ShareFile(..)
                    | What::SoftwareFile
            ),
            At::Files => *w == What::Wallet,
            _ => false,
        })
    })
}

/// What place `p` of a plan keeps besides its vaults' sticks, by code.
fn pieces_at(m: &Mapped, p: usize) -> Vec<Text> {
    let at = m.places.iter().filter(|s| s.at == At::Place(p));
    sorted(
        at.flat_map(|s| &s.holds)
            .filter(|(w, _)| !matches!(w, What::VaultStick(_)))
            .map(|(w, _)| what_code(*w))
            .collect(),
    )
}

/// What a plan keeps as files and in the watch-only software, by code.
fn elsewhere(m: &Mapped) -> Vec<Text> {
    let at = m
        .map
        .iter()
        .filter(|s| matches!(s.at, At::Files | At::Software));
    sorted(
        at.flat_map(|s| s.holds.iter().map(move |(w, _)| (s.at, *w)))
            .map(|(at, w)| text!("{} {}", &*at_code(at), &*what_code(w)))
            .collect(),
    )
}

fn sorted(mut all: Vec<Text>) -> Vec<Text> {
    all.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
    all
}

/// Whether the plan `to` changes, from `from`, what stays as made after the lock: anything on paper
/// or in a file, the software and its form, and how the description is split while any of it
/// (`pieces`) is on paper or in a file.
fn changes_files(from: (&Answers, &Mapped), to: (&Answers, &Mapped), pieces: bool) -> bool {
    let ((a, was), (b, now)) = (from, to);
    (0..a.places.max(b.places)).any(|p| pieces_at(was, p) != pieces_at(now, p))
        || elsewhere(was) != elsewhere(now)
        || a.software != b.software
        || a.form != b.form
        || (pieces && (a.split != b.split || a.omit != b.omit))
}

fn noted<'a>(list: &'a [([u8; 32], Vec<Text>)], id: &[u8; 32]) -> &'a [Text] {
    list.iter()
        .find(|(salt, _)| salt == id)
        .map_or(&[], |(_, t)| t.as_slice())
}

/// Whether taking `mark` out of a vault that held `before` and whose other wallets' records name
/// `others` takes what the backup did not put there: a key or its passphrase never leaves a vault
/// that keeps any record of another wallet, whose keys may come from it unseen.
fn foreign(part: &WalletPart, mark: Mark, before: &[Text], others: &[Text]) -> Option<Foreign> {
    let held = |name: Name| {
        let name = name.to_text();
        before.iter().any(|t| t.eq_ignore_ascii_case(&name))
    };
    let same = part.same.as_ref();
    let of = |s: usize| {
        let name = part.shape.seeds.get(s).map(|x| &x.name);
        name.into_iter().chain(part.base.get(s))
    };
    let was_there = match mark {
        Mark::Seed(_) | Mark::Pass(_) if !others.is_empty() => return Some(Foreign::Other),
        Mark::Seed(s) => of(s).any(|fp| held(Name::key(fp, false)) || held(Name::key(fp, true))),
        Mark::Pass(s) => of(s).any(|fp| held(Name::key(fp, true))),
        Mark::PassAlone(s) => of(s).any(|fp| held(Name::passphrase(fp))),
        Mark::Wallet => same.is_some_and(|w| held(Name::wallet(w))),
        // Whatever its text: another split of the description is another text of the share.
        Mark::Share(j) => same.is_some_and(|w| {
            let share = |t: &Text| match Name::read(t) {
                Some(Name::Share(of, n, _)) => *of == **w && usize::from(n) == j + 1,
                _ => false,
            };
            before.iter().any(share)
        }),
        Mark::Other => false,
    };
    was_there.then_some(Foreign::Before)
}

enum Foreign {
    Before,
    Other,
}

impl BackupFlow {
    /// A wallet's backup past its lock and not done, whose plan may change with no write running.
    pub(crate) fn plan_changes(&self) -> bool {
        self.kind.is_wallet()
            && self.made
            && self.step != Step::Done
            && self.live.writing.is_none()
            && self.live.asked.is_none()
    }

    /// Costs two maps of the plan. The wallet's plan becomes `to`, or stays as it was: a vault
    /// whose contents changed is not the one sealed, so its sticks are to be written again, and a
    /// vault the plan now has starts the round that fills it.
    pub(crate) fn wallet_plan(&mut self, to: &Answers, c: &Compute) -> Result<(), Stays> {
        if !self.plan_changes() {
            return Ok(());
        }
        let Some((shape, from)) = self
            .wallet
            .as_ref()
            .and_then(|w| Some((w.shape.shape(), w.answers()?)))
        else {
            return Ok(());
        };
        let (was, now) = (Mapped::of(c, &shape, &from), Mapped::of(c, &shape, to));
        let pieces = self.wallet.as_ref().is_some_and(|w| w.pieces);
        if changes_files((&from, &was), (to, &now), pieces) {
            return Err(Stays::Files);
        }
        let kept = (self.plan.clone(), self.slots.clone());
        let sticks: Vec<_> = (0..self.slots.len()).map(|k| self.vaults_of(k)).collect();
        self.replan(to, &now);
        if let Err(why) = self.plan_kept(&kept.1, &sticks, (&shape, to, &now)) {
            (self.plan, self.slots) = kept;
            return Err(why);
        }
        // As Make the checklist asks before the lock, and not of a held key alone: of a seed whose key
        // was not here at the lock too.
        let mut all = shape.clone();
        all.seeds.iter_mut().for_each(|x| x.here = true);
        let nowhere = |m: &Mapped, s| faraday_plan::kept_nowhere_on(&all, m, &[s]).is_some();
        if (0..shape.seeds.len()).any(|s| nowhere(&now, s) && !nowhere(&was, s)) {
            (self.plan, self.slots) = kept;
            return Err(Stays::Nowhere);
        }
        self.put_by((&shape, &from, &was));
        // What stopped the last copy, and what a vault was last sealed without, are of the plan
        // before.
        self.live.make_why = None;
        let same =
            |v: usize| sealed_marks(&was, &shape, &from, v) == sealed_marks(&now, &shape, to, v);
        if let Some(w) = self.wallet.as_mut() {
            w.lacks.retain(|(v, _)| same(*v));
            w.answers = to.to_text();
            // Split another way, each share is another text, which cannot be made here.
            if from.split != to.split || from.omit != to.omit {
                w.shares.clear();
            }
        }
        self.live.reading = None;
        // The public files go to the stick the plan names now, and what each stick is owed is worked
        // out of it again.
        self.files_moved(to, &now);
        self.owe(&shape, to, &now);
        self.unseal_changed(&shape, to, &now);
        self.made_plan_changed(false);
        self.end_empty_round();
        self.round_takes(&shape, to, &now);
        Ok(())
    }

    /// A round with no vault left to fill, the vault added taken off the plan again, is over: the
    /// flow is back at its writes, or at the lock where a vault of the plan is not sealed.
    pub(crate) fn end_empty_round(&mut self) {
        if !self.adding || !self.round_vaults().is_empty() {
            return;
        }
        self.adding = false;
        let sealed = |v: &usize| self.vault_sealed(*v);
        self.step = if self.plan.used_vaults().iter().all(sealed) {
            Step::Write
        } else {
            Step::Lock
        };
    }

    /// Costs a map of the plan for a wallet's flow in its round: what each vault the round fills
    /// takes, worked out again at a start.
    pub(crate) fn round_again(&mut self, c: &Compute) {
        let kept = self.wallet.as_ref().filter(|_| self.adding);
        if let Some((shape, a)) = kept.and_then(|w| Some((w.shape.shape(), w.answers()?))) {
            let m = Mapped::of(c, &shape, &a);
            self.round_takes(&shape, &a, &m);
        }
    }

    /// What each vault the round fills takes of the plan `a`, mapped as `m`.
    fn round_takes(&mut self, shape: &Shape, a: &Answers, m: &Mapped) {
        let takes = self
            .round_vaults()
            .into_iter()
            .map(|v| (v, sealed_marks(m, shape, a, v)))
            .collect();
        if let Some(w) = self.wallet.as_mut() {
            w.takes = takes;
        }
    }

    /// The plan drawn from the answers `a` mapped as `m`: what the flow knows of each vault stays,
    /// a vault the plan no longer names too.
    fn replan(&mut self, a: &Answers, m: &Mapped) {
        let mut plan = plan_of(a, m);
        if plan.vaults.len() < self.plan.vaults.len() {
            plan.vaults
                .resize(self.plan.vaults.len(), VaultPlan::default());
        }
        for (vp, old) in plan.vaults.iter_mut().zip(&self.plan.vaults) {
            *vp = old.clone();
        }
        self.plan = plan;
        self.sync_slots();
    }

    /// Whether the plan as it is now keeps what the plan with the sticks `slots`, each of the
    /// vaults `held`, may not lose.
    fn plan_kept(
        &self,
        slots: &[crate::sticks::Slot],
        held: &[Vec<usize>],
        (shape, a, m): (&Shape, &Answers, &Mapped),
    ) -> Result<(), Stays> {
        for (old, vaults) in slots.iter().zip(held) {
            let now = self.slots.iter().position(|s| s.target == old.target);
            // A stick that carries files never leaves the plan.
            if now.is_none() && !old.files.is_empty() {
                return Err(Stays::Files);
            }
            if old.written.is_some() && now.is_none_or(|k| self.vaults_of(k) != *vaults) {
                return Err(Stays::Written);
            }
        }
        let Some(part) = self.wallet.as_ref() else {
            return Ok(());
        };
        let waiting: Vec<usize> = (0..shape.seeds.len())
            .filter(|&s| {
                let names = [part.shape.seeds.get(s).map(|x| &x.name), part.base.get(s)];
                part.held.iter().any(|h| {
                    names
                        .iter()
                        .flatten()
                        .any(|name| name.eq_ignore_ascii_case(h))
                })
            })
            .collect();
        if a.stickless(shape).is_some()
            || waiting.iter().any(|&s| !self.on_a_stick(s, shape, m))
            || faraday_plan::kept_nowhere_on(shape, m, &waiting).is_some()
        {
            return Err(Stays::KeyWaits);
        }
        for (v, had) in &part.sealed {
            let Some(id) = self.plan.vaults.get(*v).and_then(|vp| vp.salt) else {
                continue;
            };
            if !self.plan.used_vaults().contains(v) {
                continue;
            }
            let now = sealed_marks(m, shape, a, *v);
            let (before, others) = (noted(&part.before, &id), noted(&part.others, &id));
            for mark in had.iter().filter(|k| !now.contains(k)) {
                match foreign(part, Mark::of(*mark), before, others) {
                    Some(Foreign::Other) => return Err(Stays::OtherWallet(*v)),
                    Some(Foreign::Before) => return Err(Stays::WasThere(*v)),
                    None => {}
                }
            }
        }
        Ok(())
    }

    /// Whether a stick of the plan keeps seed `s`: that of a vault that holds any of it, or one that
    /// carries a file of its own.
    fn on_a_stick(&self, s: usize, shape: &Shape, m: &Mapped) -> bool {
        let Some(name) = shape.seeds.get(s).map(|x| x.name.to_lowercase()) else {
            return false;
        };
        self.slots.iter().enumerate().any(|(k, slot)| {
            let mut vaults = self.vaults_of(k).into_iter();
            vaults.any(|v| m.seed_in_vault(v, s))
                || slot
                    .files
                    .iter()
                    .any(|n| !self.public.contains(n) && n.contains(&*name))
        })
    }

    /// The plan `was` is about to change: what it put in a vault that is still to fill may be there
    /// by the person's hand, beside what the vault was last sealed with, though no lock found it
    /// whole. Kept with that, it is looked for when the vault is sealed (`still_holds`).
    fn put_by(&mut self, (shape, a, was): (&Shape, &Answers, &Mapped)) {
        let filling = self.plan.used_vaults().into_iter();
        let filling: Vec<usize> = filling.filter(|v| !self.made_in.contains(v)).collect();
        let Some(part) = self.wallet.as_mut() else {
            return;
        };
        for v in filling {
            let at = part.sealed.iter().position(|(u, _)| *u == v);
            let at = at.unwrap_or_else(|| {
                part.sealed.push((v, Vec::new()));
                part.sealed.len() - 1
            });
            let marks = &mut part.sealed[at].1;
            let more = sealed_marks(was, shape, a, v);
            for mark in more {
                if !marks.contains(&mark) {
                    marks.push(mark);
                }
            }
        }
    }

    /// Each vault the key was made in whose contents in the plan are not what it was sealed with is
    /// one to fill: its sealing is no copy of it, and its sticks are not written.
    fn unseal_changed(&mut self, shape: &Shape, a: &Answers, m: &Mapped) {
        let Some(part) = self.wallet.as_ref() else {
            return;
        };
        let stale: Vec<usize> = self
            .plan
            .used_vaults()
            .into_iter()
            .filter(|v| self.made_in.contains(v))
            .filter(|&v| {
                let had = part.sealed.iter().find(|(u, _)| *u == v);
                let had = had.map_or(&[][..], |(_, marks)| marks.as_slice());
                let now = sealed_marks(m, shape, a, v);
                now.iter().any(|k| !had.contains(k)) || had.iter().any(|k| !now.contains(k))
            })
            .collect();
        self.made_in.retain(|v| !stale.contains(v));
        self.sealing.retain(|s| !stale.contains(&s.vault));
        self.live.unsealed.retain(|v| !stale.contains(v));
        if let Some(w) = self.wallet.as_mut() {
            w.lacks.retain(|(v, _)| !stale.contains(v));
        }
        for k in 0..self.slots.len() {
            if self.vaults_of(k).iter().any(|v| stale.contains(v)) {
                self.slots[k].written = None;
            }
        }
    }
}
