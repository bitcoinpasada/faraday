//! The files a wallet's plan keeps on its sticks (`docs/BACKUP-FLOW.md` §10.2, §17.12): each name
//! handed over at Lock and write is given to the one stick the plan names for it, and what the plan
//! keeps on a stick that the flow has no file for is owed. A stick that is owed a file is never
//! written, and no key is let go while one is.

use faraday_crypto::work::Compute;
use faraday_plan::{
    Answers, At, Mapped, Shape, What, holds_at, is_file, public_stick_on, what_code,
};
use faraday_present::wallet_files::StickFile;
use faraday_text::Text;

use crate::BackupFlow;
use crate::kind::Step;
use crate::plan::{PublicOn, Target, target_stick};
use crate::sticks::Slot;
use crate::wallet::{OnStick, Owed, WalletPart};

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

    /// The files made for the sticks at places go to them: each stick is given those of the things the
    /// plan, mapped as `m`, keeps on it, beside its vault or alone.
    pub(crate) fn assign_stick_files(&mut self, m: &Mapped, files: Vec<StickFile>) {
        let part = self.wallet.get_or_insert_with(WalletPart::blank);
        let reads = files
            .iter()
            .filter_map(|f| Some((f.name.clone(), f.reads.clone()?)));
        part.readback = reads.collect();
        let files = files.into_iter().map(|f| OnStick {
            what: what_code(f.what),
            name: f.name,
            sha: f.sha,
        });
        part.stick = files.collect();
        for s in &mut self.slots {
            for name in kept_on(&part.stick, m, s.target) {
                if !s.files.contains(&name) {
                    s.files.push(name);
                }
            }
        }
    }

    /// The plan became `a`, mapped as `m`, past the lock: the public files go to the stick it names
    /// for them now, each file made for a place to the stick that keeps it there now, and a stick
    /// given other files than it had is to write again.
    pub(crate) fn files_moved(&mut self, a: &Answers, m: &Mapped) {
        let on = self
            .wallet_public_target()
            .filter(|_| public_stick_on(a, m));
        let stick = self.wallet.as_ref().map_or(&[][..], |w| &w.stick);
        for s in &mut self.slots {
            let mut files = s.files.clone();
            files.retain(|n| !self.public.contains(n) && !stick.iter().any(|f| f.name == *n));
            let public = self.public.iter().filter(|_| on == Some(s.target)).cloned();
            for name in public.chain(kept_on(stick, m, s.target)) {
                if !files.contains(&name) {
                    files.push(name);
                }
            }
            let same = files.len() == s.files.len() && files.iter().all(|n| s.files.contains(n));
            if !same {
                s.files = files;
                s.written = None;
            }
        }
    }

    /// The SHA-256 the wallet's public file `name` was handed over with, wherever the plan keeps it;
    /// none for a name the plan has no public file of.
    pub(crate) fn public_sha(&self, name: &Text) -> Option<[u8; 32]> {
        let w = self.wallet.as_ref()?;
        let public = w
            .public
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, sha)| *sha);
        public.or_else(|| w.stick.iter().find(|f| f.name == *name)?.sha)
    }

    /// Whether the stick of `slot`, which takes `files`, takes no secret with them: it is the one the
    /// public files go on. A public file the plan keeps at a place may stand beside a secret there.
    pub(crate) fn takes_no_secret(&self, slot: usize, files: &[Text]) -> bool {
        let stick = self.wallet.as_ref().map_or(&[][..], |w| &w.stick);
        let target = self.slots.get(slot).map(|s| s.target);
        let on_it = self.wallet.is_some() && target == self.wallet_public_target();
        let kept_there = |n: &Text| stick.iter().any(|f| f.name == *n);
        let mut files = files.iter();
        on_it || files.any(|n| self.public.contains(n) && !kept_there(n))
    }

    /// Whether the stick of `slot` is given a file of seed `s`, named `name` in lower case.
    pub(crate) fn gives_seed(&self, slot: &Slot, s: usize, name: &str) -> bool {
        let stick = self.wallet.as_ref().map_or(&[][..], |w| &w.stick);
        slot.files.iter().any(|n| {
            // A file made for a place's stick is known by the thing of the plan it is; a wallet may be
            // named like its key.
            let made = stick.iter().find(|f| f.name == *n);
            match made.map(|f| faraday_plan::what_read(&f.what)) {
                Some(what) => what.and_then(seed_of) == Some(s),
                None => !self.public.contains(n) && n.contains(name),
            }
        })
    }

    /// Whether the stick at `at` is given every file `what` was made as, and there is one.
    fn has_stick_files(&self, m: &Mapped, at: At, what: What) -> bool {
        let mut names = self
            .wallet
            .iter()
            .flat_map(|w| made_as(&w.stick, what))
            .peekable();
        let mut slots = self.slots.iter();
        let slot = slots.find(|s| target_stick(&m.map, s.target) == Some(at));
        names.peek().is_some() && slot.is_some_and(|s| names.all(|n| s.files.contains(n)))
    }

    /// Works out what the plan `a`, mapped as `m`, keeps on a stick that this flow has no file for.
    pub(crate) fn owe(&mut self, shape: &Shape, a: &Answers, m: &Mapped) {
        let on = |at: At| {
            self.slots.iter().map(|s| s.target).find(|&t| match at {
                At::Files => t == Target::Files,
                _ => target_stick(&m.map, t) == Some(at),
            })
        };
        let named = |at: At, what: What| Owed {
            on: on(at),
            file: Some(what.label(shape, "")),
        };
        let mut owed: Vec<Owed> = m
            .files_not_made()
            .filter(|&(at, w)| !self.has_stick_files(m, at, w))
            .map(|(at, w)| named(at, w))
            .collect();
        for what in holds_at(&m.map, At::Files) {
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

/// The seed a file at a place is of.
fn seed_of(what: What) -> Option<usize> {
    let string = faraday_plan::codex32::string_of(what).map(|(i, _)| i);
    what.seed_stick_file_seed().or(string)
}

/// The names of the files, of those made for `stick`s at places, that the plan mapped as `m` keeps on
/// the stick `target`.
fn kept_on(stick: &[OnStick], m: &Mapped, target: Target) -> Vec<Text> {
    let at = target_stick(&m.map, target);
    at.into_iter()
        .flat_map(|at| holds_at(&m.map, at))
        .filter(|what| is_file(*what))
        .flat_map(|what| made_as(stick, what).cloned())
        .collect()
}

/// The names of the files `what` was made as.
fn made_as(stick: &[OnStick], what: What) -> impl Iterator<Item = &Text> {
    let code = what_code(what);
    stick
        .iter()
        .filter(move |f| f.what == code)
        .map(|f| &f.name)
}
