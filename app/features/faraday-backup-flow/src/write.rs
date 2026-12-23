//! The Write step's stick (`docs/BACKUP-FLOW.md` §4.6): the one stick put in is checked, then each
//! of its files is taken from the Outbox, hashed (a job), written, read back and compared (a job),
//! one at a time and the vaults first. A vault's name taken by a file nothing proves stops the
//! write for **Overwrite** (a hold) or **Save beside** (a tap), and going back writes no more of
//! that stick's files (F203).

use faraday_bip::keys::Fingerprint;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{
    FileKind, FileView, HoldToFlow, Release, ReleaseAway, RemoveFile, TakeFile, ToFiles,
    WaitingItem,
};
use faraday_kernel::{Ctx, FlowFx, FlowMsg, Job, JobKind, KeyId, Public, Underway, View};
use faraday_port::Failure;
use faraday_port::bytes::Bytes;
use faraday_port::storage::{
    self, Codes, OnTaken, Sha256, StickId, StickInfo, Written as Answered,
};
use faraday_present::wallet_files::ReadBack;
use faraday_text::{Text, text};

use crate::figures::own_name;
use crate::live::{Purpose, Reading, Writing};
use crate::sticks::{Bound, Confirm, Problem, Written};
use crate::{BackupFlow, Own, RoomRead, Step, Wrote};

/// Hashes the bytes of a file taken from the Outbox before its write.
pub const WRITE: JobKind = JobKind("backup_flow.write");
/// Compares a file read back off the stick with the bytes written.
pub const READ_BACK: JobKind = JobKind("backup_flow.read_back");

/// Which stick and which file an answer is for.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct At {
    /// The stick's id.
    stick: Text,
    /// The file's name.
    name: Text,
}

/// What a file's write does where its name is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taking {
    /// A vault: the stick answers with the file it holds, unless that file is a proved copy.
    Ask,
    /// Written beside, under a free name: a plain file, a vault the flow made, or **Save beside**.
    Beside,
    /// Written over the file whose SHA-256 this is: **Overwrite**, held.
    Over([u8; 32]),
}

/// One file of a stick's write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sending {
    /// Its name in the Outbox, and the name it is written under.
    pub name: Text,
    /// A vault's SHA-256 as sealed: the bytes taken must have it. `None` for a plain file.
    pub sealed: Option<[u8; 32]>,
    /// A wallet's public file's SHA-256 as it was handed over: the bytes taken must have it.
    pub is: Option<[u8; 32]>,
    /// The file holds a secret: no hash of it is kept.
    pub secret: bool,
    /// Its length, where known.
    pub len: u64,
    /// What its write does where its name is taken.
    pub taking: Taking,
    /// The name this flow wrote it under where that picture did not read back: it is written over it.
    pub again: Option<Text>,
}

/// What the codes of a public picture hold, and the SHA-256 that must have.
type Held = (Vec<Bytes>, [u8; 32]);

/// A vault's name taken by a file nothing proves: the write waits for the person (F203).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taken {
    /// The vault's file.
    pub name: Text,
    /// The file on the stick under that name.
    pub on_stick: Text,
    /// That file's SHA-256; none where it could not be read, and then it is never overwritten.
    pub sha: Option<[u8; 32]>,
    /// The name **Save beside** writes under.
    pub beside: Text,
}

/// The write job: the bytes taken and their SHA-256.
fn hash(input: (At, Bytes), c: &Compute) -> FlowMsg<Step, Own> {
    let (at, bytes) = input;
    let sha = faraday_crypto::sha256_whole(c, bytes.expose());
    FlowMsg::Own(Own::Hashed {
        stick: at.stick,
        name: at.name,
        bytes,
        sha,
    })
}

/// The read back job: the file read back has the SHA-256 written, and a public picture's codes hold what
/// it was made to hold.
fn compare(input: (At, Bytes, [u8; 32], Option<Held>), c: &Compute) -> FlowMsg<Step, Own> {
    let (at, bytes, sha, held) = input;
    let is = |bytes: &[u8], sha| faraday_crypto::sha256_whole(c, bytes) == sha;
    let reads = held.is_none_or(|(codes, sha)| {
        let all = codes.iter().flat_map(|code| code.expose().iter().copied());
        is(&all.collect::<Vec<u8>>(), sha)
    });
    let same = reads && is(bytes.expose(), sha);
    FlowMsg::Own(Own::BackChecked {
        stick: at.stick,
        name: at.name,
        same,
    })
}

/// Whether the `codes` of a secret picture are its key's (`main`'s `secret_picture_reads`): there is
/// one, and while the key with fingerprint `fp` is loaded it is the only one and holds the digits of its
/// words, or its codex32 string at share index `at`.
fn secret_reads(cx: &Ctx<'_>, fp: &Text, at: Option<u8>, codes: &[Bytes]) -> bool {
    let keys = cx.view.session.keys();
    let key = fp.parse().ok().and_then(|fp| keys.position(fp));
    match (key, codes) {
        (_, []) => false,
        (None, _) => true,
        (Some(key), [one]) => match at {
            None => keys.seedqr_reads_as(cx.compute, key, one.expose()),
            Some(at) => keys.codex32_reads_as(key, at, one.expose()),
        }
        .unwrap_or(true),
        (Some(_), _) => false,
    }
}

/// The first free name beside `name` among `listing`: its stem, `-2` and on, then its extension.
pub(crate) fn beside_name(name: &str, listing: &[(Text, u64)]) -> Text {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s, Some(e)),
        None => (name, None),
    };
    let taken = |n: &str| listing.iter().any(|(x, _)| faraday_fat::same_name(x, n));
    (2u32..)
        .map(|k| match ext {
            Some(e) => text!("{stem}-{k}.{e}"),
            None => text!("{stem}-{k}"),
        })
        .find(|n| !taken(n))
        .unwrap_or_default()
}

/// The length of the Outbox file `name`, where the session holds it.
pub(crate) fn outbox_len(name: &str, view: &View<'_>) -> u64 {
    let mut out = view.session.outbox().iter();
    out.find(|f| f.name.as_str() == name)
        .and_then(|f| view.session.file_len(f.id))
        .map_or(0, |n| n as u64)
}

/// Whether `name` is a write's leftover part: ends in `.part`, any case, read in place.
fn part_left(name: &str) -> bool {
    name.len()
        .checked_sub(5)
        .and_then(|at| name.get(at..))
        .is_some_and(|tail| tail.eq_ignore_ascii_case(".part"))
}

/// The names of a listing, but the files the stick's own write puts there (numbered copies too)
/// and a write's leftover part.
fn others(listing: &[(Text, u64)], own: &[Text]) -> Vec<Text> {
    let mut names: Vec<Text> = listing
        .iter()
        .map(|(n, _)| n.clone())
        .filter(|n| !own_name(own, n) && !part_left(n.as_str()))
        .collect();
    names.sort();
    names
}

impl BackupFlow {
    /// The slot the Write card is for: the stick being written or read, else the stick the person
    /// pressed, else the first not written.
    pub(crate) fn write_slot(&self) -> Option<usize> {
        if let Some(w) = &self.live.writing {
            return Some(w.slot);
        }
        if let Some(r) = &self.live.reading {
            return Some(r.slot);
        }
        let open = |k: usize| self.slots.get(k).is_some_and(|s| s.written.is_none());
        self.live
            .want
            .filter(|&k| open(k))
            .or_else(|| (0..self.slots.len()).find(|&k| open(k)))
    }

    /// The files the stick of `slot` takes, the vaults first: each vault as sealed, then its
    /// own files and the files its write carries last. A public file never goes with a secret
    /// one: that is refused with the secret file's name. A stick for which the plan keeps a file the
    /// flow does not have, one whose file is gone or whose seed's file is marked no secret, and one
    /// with nothing to take are refused too: none of them is ever written.
    pub(crate) fn sends(&self, slot: usize, view: &View<'_>) -> Result<Vec<Sending>, Problem> {
        let mut out = Vec::new();
        for v in self.vaults_of(slot) {
            let new = self.plan.vaults.get(v).is_some_and(|p| !p.existing);
            let taking = if new { Taking::Beside } else { Taking::Ask };
            if let Some(s) = self.sealed_of(v) {
                out.push(Sending {
                    name: s.name.clone(),
                    sealed: Some(s.sha),
                    is: None,
                    secret: false,
                    len: s.len as u64,
                    taking,
                    again: None,
                });
            } else if let Some(w) = self.wallet.as_ref().filter(|_| self.kind.is_wallet()) {
                let lacks = w.lacks.iter().find(|(u, _)| *u == v);
                return Err(Problem::NotWhole(v, lacks.map(|(_, lack)| lack.clone())));
            } else {
                return Err(Problem::NoVault(v));
            }
        }
        let mut plain: Vec<Text> = self
            .slots
            .get(slot)
            .map(|s| s.files.clone())
            .unwrap_or_default();
        for n in self.last_write_files(slot) {
            if !plain.contains(&n) {
                plain.push(n);
            }
        }
        if let Some(owed) = self.owed_on(slot) {
            return Err(Problem::Owes(owed));
        }
        let public = self.takes_no_secret(slot, &plain);
        for n in plain {
            let Some(file) = self.file_out(&n, view) else {
                return Err(Problem::FileGone(n));
            };
            if public && file.secret {
                return Err(Problem::PublicSecret(n));
            }
            let secret = file.secret;
            let is = match &self.wallet {
                Some(_) if self.public.contains(&n) || self.public_sha(&n).is_some() => {
                    let handed = self.public_sha(&n);
                    // One of Files has no hash here: its bytes are asked as they are taken.
                    let other = |now: [u8; 32]| Some(now) != handed;
                    if handed.is_none() || view.session.file_sha(file.id).is_some_and(other) {
                        return Err(Problem::Replaced(n));
                    }
                    handed
                }
                // A seed's file: its name says which seed, and its mark that the person let it out.
                Some(_) if !secret => return Err(Problem::Replaced(n)),
                _ => None,
            };
            out.push(Sending {
                len: view.session.file_len(file.id).map_or(0, |n| n as u64),
                name: n,
                sealed: None,
                is,
                secret,
                taking: Taking::Beside,
                again: None,
            });
        }
        // A stick with nothing to write would count as written with nothing on it.
        if out.is_empty() {
            return Err(Problem::Nothing);
        }
        Ok(out)
    }

    /// The sticks changed at Write: a stick pulled under its write counts nothing; two sticks in
    /// wait for one; one stick in is read for the stick the card is for.
    pub(crate) fn sticks_at_write(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let fx = FlowFx::<BackupFlow>::none();
        if self.step != Step::Write || self.shown() != Step::Write {
            return fx;
        }
        let sticks = &cx.view.facts.sticks;
        let listed = |id: &Text| sticks.listed.iter().any(|s| s.id.0 == *id);
        self.live.ignored.retain(|id| listed(id));
        if self.live.writing.as_ref().is_some_and(|w| !listed(&w.id)) {
            self.live.writing = None;
            self.live.reading = None;
            self.live.problem = Some(Problem::Pulled);
        }
        if self.live.reading.as_ref().is_some_and(|r| !listed(&r.id)) {
            self.live.reading = None;
            self.live.problem = None;
        }
        let ignored = &self.live.ignored;
        let held = |s: &&StickInfo| !ignored.contains(&s.id.0);
        // The slot **Use the boot stick** was chosen for reads the boot stick's data partition,
        // which stays in; every other slot reads a stick put in.
        let on_boot = self
            .write_slot()
            .and_then(|k| self.slots.get(k))
            .is_some_and(|s| s.boot && s.bound.is_none());
        let ins: Vec<&StickInfo> = sticks
            .listed
            .iter()
            .filter(|s| {
                s.boot == on_boot
                    && !(on_boot && faraday_boot::layout::is_boot_label(s.label.as_bytes()))
            })
            .collect();
        self.live.crowd = ins.len() > 1;
        if self.live.crowd || self.live.writing.is_some() || self.live.reading.is_some() {
            return fx;
        }
        let Some(info) = ins.into_iter().find(held) else {
            return fx;
        };
        let Some(slot) = self.write_slot() else {
            return fx;
        };
        let problem = if faraday_boot::layout::is_boot_label(info.label.as_bytes()) {
            Some(Problem::Boot)
        } else {
            match sticks.problems.iter().find(|(id, _)| *id == info.id) {
                Some((_, true)) => Some(Problem::ReadOnly),
                Some((_, false)) => Some(Problem::NotFat),
                None => None,
            }
        };
        self.live.problem = None;
        self.live.reading = Some(Reading {
            id: info.id.0.clone(),
            slot,
            purpose: self.bind_purpose(slot),
            label: info.label.clone(),
            make: info.make.clone(),
            serial: info.serial,
            listing: info.files.clone(),
            pending: Vec::new(),
            space_pending: problem.is_none(),
            free: None,
            files: crate::live::ReadFiles::default(),
            problem: problem.clone(),
            short: None,
            picks: Vec::new(),
            bound: false,
            hold: false,
            differs: None,
            declined: Vec::new(),
            boot: on_boot,
            checked: false,
            first: false,
            chosen: false,
            under: Underway,
        });
        if problem.is_some() {
            return fx;
        }
        fx.ask(
            storage::Space {
                stick: info.id.clone(),
            },
            info.id.0.clone(),
            |stick, room| {
                FlowMsg::Own(Own::Room {
                    stick,
                    room: match room {
                        Ok(r) => RoomRead::Free(r.free),
                        Err(Failure::NotFat) => RoomRead::NotFat,
                        Err(Failure::ReadOnly) => RoomRead::ReadOnly,
                        Err(_) => RoomRead::Unreadable,
                    },
                })
            },
        )
    }

    /// The room on the stick read: a stick that is not FAT32, cannot be written or cannot be
    /// read is refused; else the checks follow.
    pub(crate) fn room(&mut self, stick: &str, room: RoomRead, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let Some(r) = self
            .live
            .reading
            .as_mut()
            .filter(|r| r.id.as_str() == stick)
        else {
            return FlowFx::<BackupFlow>::none();
        };
        match room {
            RoomRead::Free(free) => r.free = Some(free),
            RoomRead::NotFat => r.problem = Some(Problem::NotFat),
            RoomRead::ReadOnly => r.problem = Some(Problem::ReadOnly),
            RoomRead::Unreadable => r.problem = Some(Problem::Unreadable),
        }
        r.space_pending = false;
        self.check_read(cx)
    }

    /// Whether the stick read holds a file this flow wrote for another stick: by what
    /// `holds_written` proves, or by a written file's name on a stick read as that stick.
    fn written_on(&self, r: &Reading) -> Option<Problem> {
        if let Some(p) = self.holds_written(r) {
            return Some(p);
        }
        let (k, s) = self.slots.iter().enumerate().find(|(k, s)| {
            *k != r.slot
                && s.written.as_ref().is_some_and(|w| {
                    w.label == r.label
                        && w.serial == r.serial
                        && w.files
                            .iter()
                            .any(|(n, _)| r.listing.iter().any(|(x, _)| x == n))
                })
        })?;
        let mine = self.vaults_of(r.slot);
        Some(if self.vaults_of(k).iter().any(|v| mine.contains(v)) {
            Problem::HasFirst
        } else {
            Problem::HasFilesOf(s.target)
        })
    }

    /// The checks on the stick read: a stick bound before reads as it did then, it holds nothing
    /// this flow wrote for another stick, and its files fit. Then a stick named after Bring in
    /// the sticks waits for **This is {stick}**, a second or later copy for its hold; any other
    /// is written at once.
    fn check_read(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let Some(r) = self.live.reading.as_ref() else {
            return none;
        };
        if r.problem.is_some() || r.space_pending {
            return none;
        }
        let slot = r.slot;
        let sends = match self.sends(slot, &cx.view) {
            Ok(s) => s,
            Err(p) => {
                self.refuse(p);
                return none;
            }
        };
        let own: Vec<Text> = sends.iter().map(|s| s.name.clone()).collect();
        let bound = self.slots.get(slot).and_then(|s| s.bound.as_ref());
        let target = self.slots.get(slot).map(|s| s.target);
        let mut problem = self.written_on(r);
        if problem.is_none()
            && r.purpose == Purpose::Check
            && let (Some(b), Some(t)) = (bound, target)
            && (b.label != r.label
                || b.serial != r.serial
                || others(&b.listing, &own) != others(&r.listing, &own))
        {
            problem = Some(Problem::NotRead(t));
        }
        let need: u64 = sends.iter().map(|s| s.len).sum();
        if problem.is_none()
            && let Some(free) = r.free
            && need > free
        {
            problem = Some(Problem::NoRoom(need, free));
        }
        if let Some(p) = problem {
            self.refuse(p);
            return none;
        }
        let copy = self
            .vaults_of(slot)
            .iter()
            .map(|&v| self.copy_number(v, slot))
            .max()
            .unwrap_or(0);
        let purpose = r.purpose;
        let Some(r) = self.live.reading.as_mut() else {
            return none;
        };
        r.hold = copy > 0;
        if purpose == Purpose::Bind || r.hold {
            r.checked = true;
            return none;
        }
        self.start_write(sends, cx)
    }

    /// The stick read passed its checks and waits for the person: whether that is a hold.
    pub(crate) fn awaiting(&self) -> Option<bool> {
        let r = self.live.reading.as_ref()?;
        (self.live.writing.is_none() && r.checked && r.problem.is_none() && !r.bound)
            .then_some(r.hold)
    }

    /// The person confirmed the stick read (**This is {stick}**, or the second stick's hold): its
    /// write begins.
    pub(crate) fn confirm_stick(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let Some(slot) = self.live.reading.as_ref().map(|r| r.slot) else {
            return none;
        };
        match self.sends(slot, &cx.view) {
            Ok(sends) => {
                if let Some(r) = self.live.reading.as_mut() {
                    r.checked = false;
                    r.hold = false;
                }
                self.start_write(sends, cx)
            }
            Err(p) => {
                self.refuse(p);
                none
            }
        }
    }

    /// The write of the stick read begins: its first file is taken.
    fn start_write(&mut self, sends: Vec<Sending>, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let Some(r) = self.live.reading.as_ref() else {
            return FlowFx::<BackupFlow>::none();
        };
        let Some(target) = self.slots.get(r.slot).map(|s| s.target) else {
            return FlowFx::<BackupFlow>::none();
        };
        self.live.writing = Some(Writing {
            id: r.id.clone(),
            slot: r.slot,
            target,
            pending: Vec::new(),
            done: Vec::new(),
            plain: sends
                .iter()
                .filter(|s| s.sealed.is_none())
                .map(|s| s.name.clone())
                .collect(),
            retried: Vec::new(),
            aliases: Vec::new(),
            vaults_open: sends
                .iter()
                .filter(|s| s.sealed.is_some())
                .map(|s| s.name.clone())
                .collect(),
            held: Vec::new(),
            label: r.label.clone(),
            serial: r.serial,
            queue: sends,
            taken: None,
            under: Underway,
        });
        self.next_file(cx)
    }

    /// Takes the next file of the write from the Outbox, or counts the stick once none is left.
    fn next_file(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let Some(w) = self.live.writing.as_ref() else {
            return none;
        };
        if w.taken.is_some() || !w.pending.is_empty() {
            return none;
        }
        let Some(next) = w.queue.first() else {
            return self.settle_written(cx);
        };
        let Some(file) = self.file_out(&next.name, &cx.view) else {
            return self.stop(Problem::NotChecked);
        };
        let at = At {
            stick: w.id.clone(),
            name: next.name.clone(),
        };
        none.change(TakeFile(file.id), at, |at, done| {
            FlowMsg::Own(Own::Took {
                stick: at.stick,
                name: at.name,
                bytes: done.ok(),
            })
        })
    }

    /// The file whose write is next, where `stick` and `name` are its.
    fn next_is(&self, stick: &str, name: &str) -> Option<&Sending> {
        let w = self
            .live
            .writing
            .as_ref()
            .filter(|w| w.id.as_str() == stick)?;
        w.queue.first().filter(|s| s.name.as_str() == name)
    }

    /// A file's bytes, taken from the Outbox: hashed by the write job.
    pub(crate) fn took(
        &mut self,
        stick: Text,
        name: Text,
        bytes: Option<Bytes>,
    ) -> FlowFx<BackupFlow> {
        if self.next_is(&stick, &name).is_none() {
            return FlowFx::<BackupFlow>::none();
        }
        match bytes {
            Some(bytes) => {
                FlowFx::<BackupFlow>::none().job(Job::new(WRITE, (At { stick, name }, bytes), hash))
            }
            None => self.stop(Problem::NotChecked),
        }
    }

    /// The bytes hashed: a vault's must be those sealed. The write is asked of the stick with the
    /// SHA-256 of every copy the vault is proved by (`vault_copies`): a file under the vault's
    /// name that is none of them is never replaced unasked.
    pub(crate) fn hashed(
        &mut self,
        stick: Text,
        name: Text,
        bytes: Bytes,
        sha: [u8; 32],
        cx: &Ctx<'_>,
    ) -> FlowFx<BackupFlow> {
        let Some(next) = self.next_is(&stick, &name).cloned() else {
            return FlowFx::<BackupFlow>::none();
        };
        if next.sealed.is_some_and(|s| s != sha) {
            return self.stop(Problem::NotChecked);
        }
        if next.is.is_some_and(|s| s != sha) {
            return self.stop(Problem::Replaced(name));
        }
        let mut copies = Vec::new();
        if next.sealed.is_some() {
            copies.push(Sha256(sha));
            for c in cx.view.vaults.vault_copies(&sha) {
                if c != sha {
                    copies.push(Sha256(c));
                }
            }
        }
        let on_taken = match next.taking {
            Taking::Ask => OnTaken::Ask,
            Taking::Beside => OnTaken::Beside,
            Taking::Over(over) => OnTaken::Over(Sha256(over)),
        };
        if let Some(w) = self.live.writing.as_mut() {
            w.pending.push((name.clone(), sha));
        }
        // A picture that did not read back goes over itself, never over another file of its name.
        let replace = next.again.is_some() || matches!(next.taking, Taking::Over(_));
        FlowFx::<BackupFlow>::none().ask(
            storage::Write {
                stick: StickId(stick.clone()),
                name: next.again.unwrap_or_else(|| name.clone()),
                bytes,
                copies,
                replace,
                renamed: false,
                on_taken,
            },
            At { stick, name },
            |at, answer| {
                FlowMsg::Own(Own::Wrote {
                    stick: at.stick,
                    name: at.name,
                    how: match answer {
                        Ok(Answered::Wrote { wrote_as }) => Wrote::As(wrote_as),
                        Ok(Answered::NameTaken { on_stick, sha }) => Wrote::Taken {
                            on_stick,
                            sha: sha.map(|s| s.0),
                        },
                        Err(Failure::ReadOnly) => Wrote::ReadOnly,
                        Err(_) => Wrote::Failed,
                    },
                })
            },
        )
    }

    /// What the picture `meant` must read back as; none for a file that is no picture of the plan's.
    fn reads_as(&self, meant: &Text) -> Option<&ReadBack> {
        let mut back = self.wallet.as_ref()?.readback.iter();
        back.find(|(n, _)| n == meant).map(|(_, reads)| reads)
    }

    /// The stick's answer to a file's write: written is read back, a picture for its codes too; a name taken waits for the
    /// person; a failure is a file not written.
    pub(crate) fn wrote(
        &mut self,
        stick: Text,
        name: Text,
        how: Wrote,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let Some(w) = self
            .live
            .writing
            .as_mut()
            .filter(|w| w.id == stick && w.pending.iter().any(|(n, _)| *n == name))
        else {
            return none;
        };
        match how {
            Wrote::As(wrote_as) => {
                w.aliases.retain(|(_, meant)| *meant != name);
                w.aliases.push((wrote_as.clone(), name.clone()));
                if self.reads_as(&name).is_some() {
                    return none.ask(
                        storage::ReadCodes {
                            stick: StickId(stick.clone()),
                            name: wrote_as.clone(),
                        },
                        At {
                            stick,
                            name: wrote_as,
                        },
                        |at, read| {
                            FlowMsg::Own(Own::CodesBack {
                                stick: at.stick,
                                name: at.name,
                                read: read.ok(),
                            })
                        },
                    );
                }
                none.ask(
                    storage::Read {
                        stick: StickId(stick.clone()),
                        name: wrote_as.clone(),
                    },
                    At {
                        stick,
                        name: wrote_as,
                    },
                    |at, read| {
                        FlowMsg::Own(Own::ReadBack {
                            stick: at.stick,
                            name: at.name,
                            bytes: read.ok(),
                        })
                    },
                )
            }
            Wrote::Taken { on_stick, sha } => {
                w.pending.clear();
                let listing = self
                    .live
                    .reading
                    .as_ref()
                    .map(|r| r.listing.clone())
                    .unwrap_or_default();
                if let Some(w) = self.live.writing.as_mut() {
                    w.taken = Some(Taken {
                        beside: beside_name(&name, &listing),
                        name,
                        on_stick,
                        sha,
                    });
                }
                none
            }
            Wrote::ReadOnly => self.stop(Problem::ReadOnly),
            Wrote::Failed => self.failed(&name, None, cx),
        }
    }

    /// The name a file written as `wrote_as` was meant under.
    fn meant(&self, wrote_as: &str) -> Option<Text> {
        let w = self.live.writing.as_ref()?;
        w.aliases
            .iter()
            .find(|(a, _)| a.as_str() == wrote_as)
            .map(|(_, m)| m.clone())
    }

    /// A file read back off the stick: compared by the read back job.
    pub(crate) fn read_back(
        &mut self,
        stick: Text,
        name: Text,
        bytes: Option<Bytes>,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let Some((meant, sha)) = self.waited_for(&stick, &name) else {
            return none;
        };
        match bytes {
            Some(bytes) => none.job(Job::new(
                READ_BACK,
                (At { stick, name }, bytes, sha, None),
                compare,
            )),
            None => self.failed(&meant, None, cx),
        }
    }

    /// The file written as `name` on `stick` that is being read back: the name it was meant under and
    /// the SHA-256 of the bytes written.
    fn waited_for(&self, stick: &Text, name: &Text) -> Option<(Text, [u8; 32])> {
        let meant = self.meant(name)?;
        let w = self.live.writing.as_ref().filter(|w| w.id == *stick)?;
        let (_, sha) = w.pending.iter().find(|(n, _)| *n == meant)?;
        Some((meant, *sha))
    }

    /// Costs a parse of the words where the picture is of a loaded key's seed. A picture read back off
    /// the stick (§17.12 item 10; `main`'s `flow_qr_answer`): what a secret one's codes hold is asked of
    /// its key here and goes no further; its bytes, and what a public one's codes hold, are compared by
    /// the read back job.
    pub(crate) fn codes_back(
        &mut self,
        stick: Text,
        name: Text,
        read: Option<Codes>,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let Some((meant, sha)) = self.waited_for(&stick, &name) else {
            return none;
        };
        let held = match (self.reads_as(&meant), &read) {
            (Some(ReadBack::Codes(holds)), Some(_)) => Some(Some(*holds)),
            (Some(ReadBack::Seed(fp)), Some(read)) => {
                secret_reads(cx, fp, None, &read.codes).then_some(None)
            }
            (Some(ReadBack::Codex32(fp, at)), Some(read)) => {
                secret_reads(cx, fp, Some(*at), &read.codes).then_some(None)
            }
            _ => None,
        };
        let (Some(holds), Some(read)) = (held, read) else {
            return self.failed(&meant, Some(name), cx);
        };
        let held = holds.map(|holds| (read.codes, holds));
        none.job(Job::new(
            READ_BACK,
            (At { stick, name }, read.picture, sha, held),
            compare,
        ))
    }

    /// The read back compared: the same file is written and the next is taken; another is a file
    /// not written.
    pub(crate) fn back_checked(
        &mut self,
        stick: Text,
        name: Text,
        same: bool,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackupFlow> {
        let Some(meant) = self.meant(&name) else {
            return FlowFx::<BackupFlow>::none();
        };
        if !same {
            let over = self.reads_as(&meant).is_some().then_some(name);
            return self.failed(&meant, over, cx);
        }
        let Some(w) = self
            .live
            .writing
            .as_mut()
            .filter(|w| w.id == stick && w.queue.first().is_some_and(|s| s.name == meant))
        else {
            return FlowFx::<BackupFlow>::none();
        };
        if let Some(at) = w.pending.iter().position(|(n, _)| *n == meant) {
            let (_, sha) = w.pending.remove(at);
            // What is kept of the write says nothing of a secret (BACKUP-FLOW §17.13).
            let secret = w.queue.first().is_some_and(|s| s.secret);
            w.done
                .push((name.clone(), if secret { [0; 32] } else { sha }));
        }
        let (slot, len) = (w.slot, w.queue.remove(0).len);
        w.vaults_open.retain(|n| *n != meant);
        // The stick is known again with the file this flow put on it, whatever name the vault has
        // when it is sealed once more.
        let bound = self.slots.get_mut(slot).and_then(|s| s.bound.as_mut());
        let read = self.live.reading.as_mut().filter(|r| r.id == stick);
        for listing in [bound.map(|b| &mut b.listing), read.map(|r| &mut r.listing)]
            .into_iter()
            .flatten()
        {
            listing.retain(|(n, _)| *n != name);
            listing.push((name.clone(), len));
        }
        self.next_file(cx)
    }

    /// A file that did not write or read back: a plain file is written once more, beside, or `over` the
    /// picture written under that name; a vault, or a plain file the second time, stops the write and the
    /// stick counts nothing.
    fn failed(&mut self, meant: &Text, over: Option<Text>, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let Some(w) = self.live.writing.as_mut() else {
            return FlowFx::<BackupFlow>::none();
        };
        let plain = w.plain.contains(meant);
        if plain && !w.retried.contains(meant) {
            w.retried.push(meant.clone());
            w.pending.clear();
            if let Some(next) = w.queue.first_mut() {
                next.taking = Taking::Beside;
                next.again = over;
            }
            return self.next_file(cx);
        }
        self.stop(if plain {
            Problem::NoReadBack(meant.clone())
        } else {
            Problem::NotChecked
        })
    }

    /// The write stops: the stick counts nothing and is left alone until it is pulled.
    fn stop(&mut self, p: Problem) -> FlowFx<BackupFlow> {
        if let Some(w) = self.live.writing.take() {
            self.live.ignored.push(w.id);
        }
        if let Some(r) = self.live.reading.take()
            && !self.live.ignored.contains(&r.id)
        {
            self.live.ignored.push(r.id);
        }
        self.live.problem = Some(p);
        FlowFx::<BackupFlow>::none()
    }

    /// A vault was locked by itself: a stick that stayed in is read again where its card asks for it,
    /// refused before for what its vault was locked without, or written and to be written again.
    pub(crate) fn stick_again(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let slot = self.write_slot();
        let asked = |r: &Reading| {
            matches!(r.problem, Some(Problem::NotWhole(..))) || r.bound && Some(r.slot) == slot
        };
        // While the round fills a vault the stick waits, with what this flow wrote to it.
        let at_write = self.step == Step::Write && self.live.writing.is_none();
        let again = at_write && self.live.reading.as_ref().is_some_and(asked);
        let was = again.then(|| self.live.reading.take()).flatten();
        let fx = self.sticks_at_write(cx);
        // The computer lists a stick as it was put in: what this flow wrote to it since is known here.
        if let (Some(was), Some(r)) = (was, self.live.reading.as_mut())
            && was.id == r.id
        {
            r.listing = was.listing;
        }
        fx
    }

    /// Every file written and read back: the stick counts, with the time only a checked clock
    /// gives, and waits to be pulled. A stick named after Bring in the sticks is bound to its slot.
    /// A write that put nothing on the stick counts nothing.
    fn settle_written(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        if self
            .live
            .writing
            .as_ref()
            .is_some_and(|w| w.done.is_empty())
        {
            return self.stop(Problem::Nothing);
        }
        let Some(w) = self.live.writing.take() else {
            return FlowFx::<BackupFlow>::none();
        };
        let time = cx.view.clock.checked();
        let reading = self.live.reading.as_mut().filter(|r| r.id == w.id);
        let (make, listing, free) = reading
            .as_ref()
            .map(|r| (r.make.clone(), r.listing.clone(), r.free))
            .unwrap_or_default();
        if let Some(r) = reading {
            r.bound = true;
        }
        if let Some(s) = self.slots.get_mut(w.slot) {
            let boot = s.boot;
            if s.bound.is_none() {
                s.bound = Some(Bound {
                    label: w.label.clone(),
                    make,
                    serial: w.serial,
                    listing,
                    vaults: Vec::new(),
                    free,
                    at: time,
                    confirm: Confirm::Tap,
                    picks: Vec::new(),
                    declined: Vec::new(),
                    boot,
                });
            }
            s.written = Some(Written {
                stick: w.id,
                label: w.label,
                serial: w.serial,
                time,
                files: w.done,
            });
        }
        if self.live.want == Some(w.slot) {
            self.live.want = None;
        }
        // The boot stick stays in: its write is done, and the next stick put in is read.
        if self.live.reading.as_ref().is_some_and(|r| r.boot) {
            self.live.reading = None;
        }
        FlowFx::<BackupFlow>::none()
    }

    /// The hold of each of the wallet's keys the session holds moves to this flow, before the lock
    /// seals the vaults that keep them: a vault of the backup says the backup is done, and the keys
    /// sign nothing until the last stick is written (`main`'s `wallet_hold_move`). At the lock of a
    /// round too, for the vault it added: a key released already is among them, whose old mark that
    /// vault may keep. The lock follows the session's answer.
    pub(crate) fn holds_to_flow(&self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let session = cx.view.session;
        let ours = |id: &KeyId| {
            session.key(*id).is_some_and(|k| {
                let fp = text!("{}", k.fingerprint);
                self.wallet.as_ref().is_some_and(|w| w.held.contains(&fp))
            })
        };
        let keys = session.key_ids().into_iter().filter(ours).collect();
        FlowFx::<BackupFlow>::none()
            .change(HoldToFlow(keys), (), |(), ()| FlowMsg::Own(Own::HoldsTaken))
    }

    /// The backups here, this one and those beside it, whose every stick is written.
    pub(crate) fn all_done(&self) -> Vec<Option<Text>> {
        core::iter::once(self)
            .chain(&self.beside)
            .filter(|f| f.all_written())
            .map(|f| f.subject.as_ref().map(|s| s.id.clone()))
            .collect()
    }

    /// The releases of each backup here that is written now and was not among `before`
    /// ([`BackupFlow::all_done`]): its last stick was written, or a change of its plan took the
    /// last one that was not.
    pub(crate) fn release_done(&self, before: &[Option<Text>], cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        core::iter::once(self)
            .chain(&self.beside)
            .filter(|f| !before.contains(&f.subject.as_ref().map(|s| s.id.clone())))
            .fold(FlowFx::<BackupFlow>::none(), |fx, f| {
                fx.and(self.release_written(f, cx))
            })
    }

    /// Every stick of `done`, this flow or one beside it, written: the session releases each key
    /// held for that backup (the wallet's held fingerprints), in the session or not, and none
    /// before the last stick, so a backup written in part leaves every key held (all or none). A
    /// key another wallet's backup here still keeps waits for that one's last stick
    /// (`BackupFlow::keeps`; `done`, written, keeps none).
    pub(crate) fn release_written(&self, done: &BackupFlow, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let mut fx = FlowFx::<BackupFlow>::none();
        if !done.all_written() {
            return fx;
        }
        let Some(part) = &done.wallet else {
            return fx;
        };
        let session = cx.view.session;
        for item in session.waiting() {
            let WaitingItem::Held(id) = item else {
                continue;
            };
            let ours = session.key(*id).is_some_and(|k| {
                part.held.contains(&text!("{}", k.fingerprint)) && !self.keeps(k.fingerprint)
            });
            if ours {
                fx = fx.change(Release(*id), (), |(), ()| FlowMsg::Own(Own::Released));
            }
        }
        let away: Vec<Fingerprint> = part
            .held
            .iter()
            .filter_map(|h| faraday_crypto::hex::decode_exact::<4>(h).map(Fingerprint))
            .filter(|fp| session.keys().find(*fp).is_none() && !self.keeps(*fp))
            .collect();
        if away.is_empty() {
            return fx;
        }
        fx.change(ReleaseAway(away), (), |(), ()| FlowMsg::Own(Own::Released))
    }

    /// The name taken whose file **Overwrite** may replace: one the stick could read.
    pub(crate) fn overwritable(&self) -> Option<&Taken> {
        let taken = self.live.writing.as_ref()?.taken.as_ref();
        taken.filter(|t| t.sha.is_some())
    }

    /// The file `name` a stick is written from: in the Outbox, or in Files, where a backup that is done
    /// has moved it (`written_to_files`). A secret one of Files is taken only where this flow moved it
    /// there: nothing else tells a seed's file from another of its name, an old or damaged copy that
    /// came in from a stick, say.
    fn file_out<'v>(&self, name: &str, view: &'v View<'_>) -> Option<&'v FileView> {
        let mut out = view.session.outbox().iter();
        out.find(|f| f.name.as_str() == name).or_else(|| {
            let mut files = view.session.inbox().iter();
            files
                .find(|f| f.name.as_str() == name && (!f.secret || self.live.moved.contains(&f.id)))
        })
    }

    /// The backup is done: every file it wrote moves from the Outbox to Files (`main`'s
    /// `flow_finish`), where the next lock drops a secret and a copy deleted off its stick is
    /// written again from.
    pub(crate) fn written_to_files(&mut self, view: &View<'_>) -> FlowFx<BackupFlow> {
        let wrote = |n: &Text| {
            self.sealing.iter().any(|s| s.name == *n)
                || self.public.contains(n)
                || self.slots.iter().any(|s| s.files.contains(n))
        };
        let mut fx = FlowFx::<BackupFlow>::none();
        let outbox = view.session.outbox().iter();
        let written: Vec<_> = outbox.filter(|f| wrote(&f.name)).collect();
        for f in written {
            // An older copy of the vault, under any name, would be there to unlock by mistake.
            let inbox = view.session.inbox().iter();
            for old in
                inbox.filter(|o| o.kind == FileKind::Vault && view.vaults.same_vault(o.id, f.id))
            {
                fx = fx.change(RemoveFile(old.id), (), |(), _| FlowMsg::Own(Own::Released));
            }
            self.live.moved.push(f.id);
            fx = fx.change(ToFiles(f.id), (), |(), _| FlowMsg::Own(Own::Released));
        }
        fx
    }

    /// **Overwrite**, held, on a vault's name taken: the vault goes over the file the stick
    /// showed, and nothing else (F203).
    pub(crate) fn overwrite(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        self.answer_taken(|t| t.sha.map_or(Taking::Beside, Taking::Over), cx)
    }

    /// **Save beside** on a vault's name taken: the vault goes under a free name.
    pub(crate) fn save_beside(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        self.answer_taken(|_| Taking::Beside, cx)
    }

    fn answer_taken(&mut self, how: fn(&Taken) -> Taking, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let Some(w) = self.live.writing.as_mut() else {
            return FlowFx::<BackupFlow>::none();
        };
        let Some(t) = w.taken.take() else {
            return FlowFx::<BackupFlow>::none();
        };
        if let Some(next) = w.queue.first_mut().filter(|s| s.name == t.name) {
            next.taking = how(&t);
        }
        self.next_file(cx)
    }

    /// Going back from a vault's name taken: no more of the stick's files are written, and the
    /// stick does not count.
    pub(crate) fn back_from_taken(&mut self) -> bool {
        let Some(t) = self.live.writing.as_ref().and_then(|w| w.taken.clone()) else {
            return false;
        };
        let _ = self.stop(Problem::NameTaken(t.name));
        true
    }
}
