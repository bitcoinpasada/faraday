//! The files a wallet's plan keeps on its sticks (`docs/BACKUP-FLOW.md` §10.2, §17.12): each name
//! handed over at Lock and write is given to the one stick the plan names for it, and what the plan
//! keeps on a stick that the flow has no file for is owed. A stick that is owed a file is never
//! written, and no key is let go while one is.

use faraday_crypto::work::Compute;
use faraday_plan::{Answers, At, Mapped, Shape, public_stick_on};
use faraday_text::Text;

use crate::BackupFlow;
use crate::kind::Step;
use crate::plan::{PublicOn, Target, target_stick};
use crate::wallet::Owed;

impl BackupFlow {
    /// The stick the plan names for a wallet's public files, and no other in its place: a stick they
    /// were not meant for would tell its place more than the person chose.
    fn wallet_public_target(&self) -> Option<Target> {
        match self.plan.public_on {
            PublicOn::Files => Some(Target::Files),
            PublicOn::Own => Some(Target::Public),
            PublicOn::Place => self.plan.public_stick,
        }
    }

    /// The names handed over at Lock and write go to their sticks (`main`'s `wallet_slot_files`):
    /// the `public` files to the stick the plan names for them, the `seeds`' files to the stick of
    /// files, which then carries no public file.
    pub(crate) fn assign_files(
        &mut self,
        a: &Answers,
        m: &Mapped,
        public: Vec<Text>,
        seeds: Vec<Text>,
    ) {
        let on = self
            .wallet_public_target()
            .filter(|_| public_stick_on(a, m));
        for s in &mut self.slots {
            if on == Some(s.target) {
                s.files.clone_from(&public);
            } else if s.target == Target::Files {
                s.files.clone_from(&seeds);
            }
        }
        self.public = public;
    }

    /// The plan became `a`, mapped as `m`, past the lock: the public files go to the stick it names
    /// for them now, and a stick given other files than it had is to write again.
    pub(crate) fn files_moved(&mut self, a: &Answers, m: &Mapped) {
        let on = self
            .wallet_public_target()
            .filter(|_| public_stick_on(a, m));
        for s in &mut self.slots {
            let mut files = s.files.clone();
            files.retain(|n| !self.public.contains(n));
            if on == Some(s.target) {
                files.extend(self.public.iter().cloned());
            }
            let same = files.len() == s.files.len() && files.iter().all(|n| s.files.contains(n));
            if !same {
                s.files = files;
                s.written = None;
            }
        }
    }

    /// Works out what the plan `a`, mapped as `m`, keeps on a stick that this flow has no file for.
    pub(crate) fn owe(&mut self, shape: &Shape, a: &Answers, m: &Mapped) {
        let on = |at: At| {
            self.slots.iter().map(|s| s.target).find(|&t| match at {
                At::Files => t == Target::Files,
                _ => target_stick(&m.map, t) == Some(at),
            })
        };
        let named = |at: At, what: faraday_plan::What| Owed {
            on: on(at),
            file: Some(what.label(shape, "")),
        };
        let mut owed: Vec<Owed> = m.files_not_made().map(|(at, w)| named(at, w)).collect();
        for what in faraday_plan::holds_at(&m.map, At::Files) {
            let seed = what.words_file_seed().and_then(|i| shape.seeds.get(i));
            if seed.is_some_and(|s| !self.has_seed_file(&s.name)) {
                owed.push(named(At::Files, what));
            }
        }
        if public_stick_on(a, m) && !self.has_public_files() {
            owed.push(Owed {
                on: self.wallet_public_target(),
                file: None,
            });
        }
        if let Some(w) = self.wallet.as_mut() {
            w.owed = Some(owed);
        }
    }

    /// Whether the stick of files is given a file of the seed named `name`.
    fn has_seed_file(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        self.slots
            .iter()
            .filter(|s| s.target == Target::Files)
            .flat_map(|s| &s.files)
            .any(|n| !self.public.contains(n) && n.contains(&*name))
    }

    /// Whether one stick is given every public file, and there is one.
    fn has_public_files(&self) -> bool {
        !self.public.is_empty()
            && self
                .slots
                .iter()
                .any(|s| self.public.iter().all(|n| s.files.contains(n)))
    }

    /// Costs a map of the plan where it is a wallet's. What a flow read back after a lock owes; a
    /// stick owed a file is not written, whatever its kept line says.
    pub(crate) fn files_owed(&mut self, c: &Compute) {
        let Some((shape, a)) = self
            .wallet
            .as_ref()
            .and_then(|w| Some((w.shape.shape(), w.answers()?)))
        else {
            return;
        };
        let m = Mapped::of(c, &shape, &a);
        self.owe(&shape, &a, &m);
        for k in 0..self.slots.len() {
            if self.owed_on(k).is_some() {
                self.slots[k].written = None;
            }
        }
        if self.made && self.step == Step::Done && !self.all_written() {
            self.step = Step::Write;
        }
    }

    /// Whether the wallet's plan keeps a file on a stick that this flow does not have; so too where
    /// that is not worked out.
    pub(crate) fn owes_files(&self) -> bool {
        self.wallet
            .as_ref()
            .is_some_and(|w| w.owed.as_ref().is_none_or(|o| !o.is_empty()))
    }

    /// The first file the stick of `slot` is owed: its name, or none for the public files.
    pub(crate) fn owed_on(&self, slot: usize) -> Option<Option<Text>> {
        let target = self.slots.get(slot)?.target;
        let Some(owed) = &self.wallet.as_ref()?.owed else {
            return Some(None);
        };
        owed.iter()
            .find(|o| o.on == Some(target))
            .map(|o| o.file.clone())
    }

    /// A stick a kept line says is written with nothing on it, or a wallet's with fewer files than
    /// its vaults and its own files are, is not written.
    pub(crate) fn unwritten(&mut self) {
        for k in 0..self.slots.len() {
            let takes = if self.kind.is_wallet() {
                self.vaults_of(k).len() + self.slots[k].files.len()
            } else {
                1
            };
            let s = &mut self.slots[k];
            if s.written
                .as_ref()
                .is_some_and(|w| w.files.len() < takes.max(1))
            {
                s.written = None;
            }
        }
    }
}
