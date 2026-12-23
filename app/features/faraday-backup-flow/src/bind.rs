//! Bring in the sticks (`docs/BACKUP-FLOW.md` §4.2): a stick put in while the flow is on screen is
//! read for the waiting slot, its room and each vault file on it; what it holds of the plan's
//! vaults is settled or asked; then the person confirms its place and it is bound. A vault file
//! chosen here is taken into Files, where the Vaults card opens it.

use faraday_crypto::work::Compute;
use faraday_kernel::session::{PutInbox, RemoveFile};
use faraday_kernel::{Ctx, FileId, FlowFx, FlowMsg, Job, JobKind, Public, Underway, View};
use faraday_port::ask::Memory;
use faraday_port::bytes::Bytes;
use faraday_port::storage::{self, StickId, StickInfo};
use faraday_text::Text;

use crate::live::{Purpose, ReadFiles, Reading};
use crate::plan::{Target, VaultPlan};
use crate::sticks::{Bound, Confirm, Pick, Problem, VaultRead};
use crate::vaults_step::vault_files;
use crate::write::ask_room;
use crate::{BackupFlow, Own, Step};

/// Hashes a vault file read off a stick and reads its header.
pub const READ_VAULT: JobKind = JobKind("backup_flow.read_vault");

/// Which stick and which of its files an answer is for.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Of {
    /// The stick's id.
    stick: Text,
    /// The file's name on it.
    name: Text,
}

/// The read job: the file's SHA-256, and whether its header is a vault's.
fn look(input: (Of, Bytes), c: &Compute) -> FlowMsg<Step, Own> {
    let (of, bytes) = input;
    let sha = faraday_crypto::sha256_whole(c, bytes.expose());
    let vault = faraday_vault::file::inspect(bytes.expose()).is_ok();
    FlowMsg::Own(Own::VaultLooked {
        stick: of.stick,
        name: of.name,
        file: vault.then_some((sha, bytes)),
    })
}

/// Why a vault file of `size` bytes is not read with `free` MiB of memory free, the MiB it needs and
/// those free: the file and a copy beside it must fit; not knowing, one over 4 MiB is not read.
fn too_long(size: u64, free: Option<u32>) -> Option<(u32, Option<u32>)> {
    const MIB: u64 = 1024 * 1024;
    let need = u32::try_from(size.saturating_mul(2).div_ceil(MIB)).unwrap_or(u32::MAX);
    let over = match free {
        Some(free) => need > free,
        None => size > 4 * MIB,
    };
    over.then_some((need, free))
}

/// Whether `name` is a vault file's.
pub(crate) fn is_vault_name(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".kdbx")
}

/// The SHA-256 of the vault file of Files or the Outbox named `name`.
fn sha_named(name: &Text, view: &View<'_>) -> Option<[u8; 32]> {
    let mut files = vault_files(view).into_iter();
    let (id, _) = files.find(|(_, n)| n == name)?;
    view.vaults.file_sha(id)
}

/// The vault this session has seen a file of these bytes to hold.
fn vault_seen(sha: &[u8; 32], view: &View<'_>) -> Option<[u8; 32]> {
    view.vaults.vault_of_copy(sha).map(|(id, _)| id)
}

/// The copy in Files or the Outbox of the vault `salt` whose bytes are not `sha`'s.
fn other_copy(salt: &[u8; 32], sha: &[u8; 32], view: &View<'_>) -> Option<(FileId, Text)> {
    vault_files(view).into_iter().find(|(id, _)| {
        view.vaults
            .file_sha(*id)
            .is_some_and(|has| has != *sha && vault_seen(&has, view).as_ref() == Some(salt))
    })
}

impl BackupFlow {
    /// The page opened, or was come back to: a stick already in is taken up as one put in.
    pub(crate) fn page_shown(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        self.on_screen = true;
        self.sticks_changed(cx)
    }

    /// The set of sticks changed, or a card that asks for one opened.
    pub(crate) fn sticks_changed(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        match self.step {
            Step::Sticks => self.sticks_at_bring(cx),
            _ => self.sticks_at_write(cx),
        }
    }

    /// The sticks at Bring in the sticks: a stick pulled ends its reading, two in wait for one, and
    /// one in is read for the slot wanted, while the flow is on screen and nothing secret is open.
    fn sticks_at_bring(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let fx = FlowFx::<BackupFlow>::none();
        let sticks = &cx.view.facts.sticks;
        let listed = |id: &Text| sticks.listed.iter().any(|s| s.id.0 == *id);
        self.live.ignored.retain(|id| listed(id));
        // A stick refused as unusable is read again with each listing: it may have been put right.
        let over = |r: &Reading| {
            let unusable = matches!(
                r.problem,
                Some(Problem::NotFat | Problem::ReadOnly | Problem::Unreadable)
            );
            !listed(&r.id) || unusable
        };
        if self.live.reading.as_ref().is_some_and(over) {
            self.live.reading = None;
        }
        let ins: Vec<&StickInfo> = sticks.listed.iter().filter(|s| !s.boot).collect();
        self.live.crowd = ins.len() > 1;
        if !self.on_screen || !cx.view.facts.clean || self.live.reading.is_some() {
            return fx;
        }
        let [info] = ins[..] else {
            return fx;
        };
        if self.live.ignored.contains(&info.id.0) {
            return fx;
        }
        let Some(slot) = self.wanted_to_bind() else {
            return fx;
        };
        self.start_reading(info, slot, false, cx)
    }

    /// Starts reading the stick `info` for `slot`: its room, and what memory is free where it holds
    /// a vault file, which says which of them are read.
    pub(crate) fn start_reading(
        &mut self,
        info: &StickInfo,
        slot: usize,
        boot: bool,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackupFlow> {
        let problem = if faraday_boot::layout::is_boot_label(info.label.as_bytes()) {
            Some(Problem::Boot)
        } else {
            let mut found = cx.view.facts.sticks.problems.iter();
            found.find(|(id, _)| *id == info.id).map(|(_, only_read)| {
                if *only_read {
                    Problem::ReadOnly
                } else {
                    Problem::NotFat
                }
            })
        };
        let refused = problem.is_some();
        let vaults = info.files.iter().map(|(n, _)| n);
        let pending: Vec<Text> = vaults
            .filter(|n| !refused && is_vault_name(n))
            .cloned()
            .collect();
        let asks_memory = !pending.is_empty();
        self.live.problem = None;
        self.live.reading = Some(Reading {
            id: info.id.0.clone(),
            slot,
            purpose: self.bind_purpose(slot),
            label: info.label.clone(),
            make: info.make.clone(),
            serial: info.serial,
            listing: info.files.clone(),
            pending,
            space_pending: !refused,
            free: None,
            files: ReadFiles::default(),
            problem,
            short: None,
            picks: Vec::new(),
            bound: false,
            hold: false,
            differs: None,
            declined: Vec::new(),
            taking: Vec::new(),
            boot,
            checked: false,
            first: false,
            chosen: false,
            under: Underway,
        });
        let fx = FlowFx::<BackupFlow>::none();
        if refused {
            return fx;
        }
        let fx = ask_room(fx, &info.id);
        if !asks_memory {
            return fx;
        }
        fx.ask(Memory, info.id.0.clone(), |stick, free| {
            FlowMsg::Own(Own::MemoryFree { stick, free })
        })
    }

    /// The memory free: each vault file of the stick that fits is asked for.
    pub(crate) fn memory_free(
        &mut self,
        stick: &Text,
        free: Option<u32>,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackupFlow> {
        let mut fx = FlowFx::<BackupFlow>::none();
        let Some(r) = self.live.reading.as_mut().filter(|r| r.id == *stick) else {
            return fx;
        };
        let listing = &r.listing;
        let size = |n: &Text| listing.iter().find(|(x, _)| x == n).map_or(0, |(_, s)| *s);
        r.short = r.pending.iter().find_map(|n| too_long(size(n), free));
        r.pending.retain(|n| too_long(size(n), free).is_none());
        for name in &r.pending {
            fx = fx.ask(
                storage::Read {
                    stick: StickId(stick.clone()),
                    name: name.clone(),
                },
                Of {
                    stick: stick.clone(),
                    name: name.clone(),
                },
                |of, read| {
                    FlowMsg::Own(Own::VaultCame {
                        stick: of.stick,
                        name: of.name,
                        bytes: read.ok(),
                    })
                },
            );
        }
        fx.and(self.read_settled(cx))
    }

    /// The stick being read, where it is `stick` and `name` is a file of it still to come.
    fn awaits(&mut self, stick: &Text, name: &Text) -> Option<&mut Reading> {
        let r = self.live.reading.as_mut()?;
        (r.id == *stick && r.pending.contains(name)).then_some(r)
    }

    /// A vault file read off the stick: looked at by the read job. One that did not read is left out.
    pub(crate) fn vault_came(
        &mut self,
        stick: Text,
        name: Text,
        bytes: Option<Bytes>,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackupFlow> {
        if self.awaits(&stick, &name).is_none() {
            return FlowFx::<BackupFlow>::none();
        }
        match bytes {
            Some(bytes) => FlowFx::<BackupFlow>::none().job(Job::new(
                READ_VAULT,
                (Of { stick, name }, bytes),
                look,
            )),
            None => self.vault_looked(&stick, name, None, cx),
        }
    }

    /// The file looked at: kept with its SHA-256 where it is a vault's.
    pub(crate) fn vault_looked(
        &mut self,
        stick: &Text,
        name: Text,
        file: Option<([u8; 32], Bytes)>,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackupFlow> {
        let Some(r) = self.awaits(stick, &name) else {
            return FlowFx::<BackupFlow>::none();
        };
        r.pending.retain(|n| *n != name);
        if let Some((sha, bytes)) = file {
            let len = bytes.expose().len();
            r.files.push(VaultRead { name, len, sha }, bytes);
        }
        self.read_settled(cx)
    }

    /// The stick's room and its files are all in: at Write the write's checks follow, at Bring in
    /// the sticks what the stick is.
    pub(crate) fn read_settled(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        let waits = |r: &Reading| {
            r.problem.is_some() || r.space_pending || !r.pending.is_empty() || r.checked || r.bound
        };
        if self.live.reading.as_ref().is_none_or(waits) {
            return none;
        }
        if self.step == Step::Write {
            return self.check_read(cx);
        }
        self.after_read(&cx.view);
        none
    }

    /// Whether the stick read reads as slot `s`'s: its label, its serial and its files.
    fn reads_like(r: &Reading, b: &Bound) -> bool {
        let sorted = |l: &[(Text, u64)]| {
            let mut l = l.to_vec();
            l.sort();
            l
        };
        b.label == r.label && b.serial == r.serial && sorted(&b.listing) == sorted(&r.listing)
    }

    /// The other place whose stick, bound and not written, the stick read reads as, and whether it
    /// holds something to tell it by.
    pub(crate) fn reads_as_bound(&self, r: &Reading) -> Option<(Target, bool)> {
        let mut slots = self.slots.iter().enumerate();
        let (_, s) = slots.find(|(k, s)| {
            *k != r.slot && s.bound.as_ref().is_some_and(|b| Self::reads_like(r, b))
        })?;
        Some((s.target, !r.listing.is_empty()))
    }

    /// A stick that reads as one bound to another place and holds something to tell it by is
    /// refused; else its vaults are settled.
    fn after_read(&mut self, view: &View<'_>) {
        let Some(r) = self.live.reading.as_ref() else {
            return;
        };
        if let Some((target, true)) = self.reads_as_bound(r) {
            return self.refuse(Problem::BoundTo(target));
        }
        self.settle_vaults(view);
    }

    /// Whether `file` of the stick is a copy of the plan's vault `v`: the session has seen those
    /// bytes hold it, or they are those of the file the vault is opened from. Lookups only.
    fn copy_of(&self, v: usize, file: &VaultRead, view: &View<'_>) -> bool {
        let Some(vp) = self.plan.vaults.get(v) else {
            return false;
        };
        if vp.salt.is_some() && vault_seen(&file.sha, view) == vp.salt {
            return true;
        }
        let named = [vp.file.as_ref(), vp.trying.as_ref()];
        let mut named = named.into_iter().flatten();
        named.any(|n| sha_named(n, view) == Some(file.sha))
    }

    /// The files read, without their bytes.
    fn read_files(&self) -> Vec<VaultRead> {
        let files = self.live.reading.iter().flat_map(|r| r.files.iter());
        files.map(|(f, _)| f.clone()).collect()
    }

    /// How the stick keeps vault `v` is `pick`.
    fn pick(&mut self, v: usize, pick: Pick) {
        if let Some(r) = self.live.reading.as_mut() {
            r.picks.retain(|(x, _)| *x != v);
            r.picks.push((v, pick));
        }
    }

    /// The first vault the stick keeps that is not settled.
    pub(crate) fn unsettled(&self) -> Option<usize> {
        let r = self.live.reading.as_ref()?;
        let mut of = self.vaults_of(r.slot).into_iter();
        of.find(|v| !r.picks.iter().any(|(x, _)| x == v))
    }

    /// The files of the stick that vault `v`, with no file chosen, may be: those no other vault of
    /// the plan has, on this stick or in the plan.
    pub(crate) fn offered(&self, v: usize, view: &View<'_>) -> Vec<VaultRead> {
        let Some(r) = self.live.reading.as_ref() else {
            return Vec::new();
        };
        let picked = |f: &VaultRead| {
            let mut picks = r.picks.iter();
            picks.any(|(x, p)| *x != v && matches!(p, Pick::Over(n) if *n == f.name))
        };
        let others =
            |f: &VaultRead| (0..self.plan.vaults.len()).any(|w| w != v && self.copy_of(w, f, view));
        let mut files = self.read_files();
        files.retain(|f| !picked(f) && !others(f));
        files
    }

    /// Settles each vault the stick keeps by what the plan knows of it, or stops at the first the
    /// person is asked about; then the stick's room is checked.
    fn settle_vaults(&mut self, view: &View<'_>) {
        while let Some(v) = self.unsettled() {
            if self
                .live
                .reading
                .as_ref()
                .is_none_or(|r| r.differs.is_some() || r.problem.is_some())
            {
                return;
            }
            let Some(vp) = self.plan.vaults.get(v).cloned() else {
                return;
            };
            if vp.found() {
                self.settle_found(v, &vp, view);
                continue;
            }
            let offer = self.offered(v, view);
            // A file not read for want of memory may be the vault.
            let short = self.live.reading.as_ref().and_then(|r| r.short);
            if let Some((need, free)) = short.filter(|_| vp.existing && offer.len() < 2) {
                return self.refuse(Problem::Memory(need, free));
            }
            match offer.as_slice() {
                [] if vp.existing => return self.refuse(Problem::NoVault(v)),
                [] => self.pick(v, Pick::New),
                // One file at an existing vault's place is that vault: the unlock proves it.
                [one] if vp.existing => {
                    let one = one.name.clone();
                    self.choose(v, &one, view);
                }
                _ => return,
            }
        }
        self.check_room(view);
    }

    /// Vault `v`, chosen or known: its copy on the stick is the one written over, the other files
    /// stay. Two copies are refused, and one that differs from the copy in Files is asked about.
    fn settle_found(&mut self, v: usize, vp: &VaultPlan, view: &View<'_>) {
        let mut files = self.read_files();
        files.retain(|f| self.copy_of(v, f, view));
        match files.as_slice() {
            [] => self.pick(v, Pick::New),
            [one] => {
                // The copy the vault is opened from is the one compared, where it is known.
                let own = vp.file.as_ref().and_then(|n| sha_named(n, view));
                let known = vp.salt.filter(|_| own != Some(one.sha));
                let differs = known.and_then(|s| other_copy(&s, &one.sha, view));
                match differs {
                    Some((file, name)) => {
                        let from = view.vaults.file_on_stick(file).cloned().unwrap_or(name);
                        if let Some(r) = self.live.reading.as_mut() {
                            r.differs = Some((v, one.name.clone(), from));
                        }
                    }
                    None => self.pick(v, Pick::Over(one.name.clone())),
                }
            }
            [a, b, ..] => self.refuse(Problem::TwoCopies(v, a.name.clone(), b.name.clone())),
        }
    }

    /// Another file of the stick that holds the same vault as `file`: the stick cannot serve that
    /// vault then.
    fn twin(&self, file: &VaultRead, view: &View<'_>) -> Option<Text> {
        let id = vault_seen(&file.sha, view);
        let mut files = self.read_files().into_iter();
        let twin = files.find(|o| {
            let same = o.sha == file.sha || id.is_some() && vault_seen(&o.sha, view) == id;
            o.name != file.name && same
        })?;
        Some(twin.name)
    }

    /// Vault `v`, with no file chosen, is the stick's file `name`: an existing vault from now.
    fn choose(&mut self, v: usize, name: &Text, view: &View<'_>) {
        let files = self.read_files();
        let Some(file) = files.iter().find(|f| f.name == *name) else {
            return;
        };
        let id = vault_seen(&file.sha, view);
        if let Some(twin) = self.twin(file, view) {
            return self.refuse(Problem::TwoCopies(v, file.name.clone(), twin));
        }
        if let Some(vp) = self.plan.vaults.get_mut(v) {
            vp.existing = true;
        }
        let differs = id.and_then(|id| other_copy(&id, &file.sha, view));
        if let Some((of, own)) = differs {
            let from = view.vaults.file_on_stick(of).cloned().unwrap_or(own);
            if let Some(r) = self.live.reading.as_mut() {
                r.differs = Some((v, file.name.clone(), from));
            }
            return;
        }
        self.pick(v, Pick::Over(file.name.clone()));
    }

    /// Whether the card's questions about the stick read may be answered.
    fn asks(&self) -> bool {
        self.step == Step::Sticks
            && self
                .live
                .reading
                .as_ref()
                .is_some_and(|r| r.problem.is_none() && !r.bound && r.pending.is_empty())
    }

    /// The stick's file `name` pressed for vault `v`, which has none chosen.
    pub(crate) fn pick_file(&mut self, v: usize, name: &Text, view: &View<'_>) {
        let offered = self.offered(v, view).iter().any(|f| f.name == *name);
        if self.asks() && self.unsettled() == Some(v) && offered {
            self.choose(v, name, view);
            self.settle_vaults(view);
        }
    }

    /// **A new vault beside them** pressed for vault `v`.
    pub(crate) fn pick_beside(&mut self, v: usize, view: &View<'_>) {
        let new = self.plan.vaults.get(v).is_some_and(|p| !p.existing);
        if self.asks() && self.unsettled() == Some(v) && new {
            self.pick(v, Pick::New);
            self.settle_vaults(view);
        }
    }

    /// Which copy of a vault to unlock, where the stick's differs from the one in Files: the
    /// stick's, or the one in Files, and then the stick's is written over only after a hold.
    pub(crate) fn use_copy(&mut self, stick: bool, view: &View<'_>) {
        if !self.asks() {
            return;
        }
        let Some(r) = self.live.reading.as_mut() else {
            return;
        };
        let Some((v, name, _)) = r.differs.take() else {
            return;
        };
        if stick {
            // The plan's vault is opened from this stick's copy, taken in when the stick is bound.
            r.taking.push(v);
            let sha = r.files.iter().find(|(f, _)| f.name == name);
            let sha = sha.map(|(f, _)| f.sha);
            self.decline_others(v, sha);
        } else {
            r.declined.push(v);
            // The plan's vault is the copy in Files.
            self.known_in_files(v, &name, view);
        }
        self.pick(v, Pick::Over(name));
        self.settle_vaults(view);
    }

    /// The sticks bound with another copy of vault `v` than the one of bytes `sha`: each is written
    /// over only after a hold.
    fn decline_others(&mut self, v: usize, sha: Option<[u8; 32]>) {
        for b in self.slots.iter_mut().filter_map(|s| s.bound.as_mut()) {
            let mut picks = b.picks.iter();
            let over = picks.find_map(|(x, p)| match p {
                Pick::Over(n) if *x == v => Some(n.clone()),
                _ => None,
            });
            let Some(over) = over else {
                continue;
            };
            let has = b.vaults.iter().find(|f| f.name == over).map(|f| f.sha);
            if has != sha && !b.declined.contains(&v) {
                b.declined.push(v);
            }
        }
    }

    /// Vault `v`, chosen on the stick as `name` and declined there, is opened from its copy in Files.
    fn known_in_files(&mut self, v: usize, name: &Text, view: &View<'_>) {
        let files = self.read_files();
        let Some(file) = files.iter().find(|f| f.name == *name) else {
            return;
        };
        let Some(id) = vault_seen(&file.sha, view) else {
            return;
        };
        let copy = other_copy(&id, &file.sha, view);
        if let (Some((_, own)), Some(vp)) = (copy, self.plan.vaults.get_mut(v))
            && !vp.found()
        {
            vp.file = Some(own);
            vp.salt = Some(id);
        }
    }

    /// Each found vault written beside files of the stick no vault is known to own, and those files.
    pub(crate) fn goes_beside(&self, view: &View<'_>) -> Vec<(usize, Vec<VaultRead>)> {
        let Some(r) = self.live.reading.as_ref() else {
            return Vec::new();
        };
        let picked = |f: &VaultRead| {
            let mut picks = r.picks.iter();
            picks.any(|(_, p)| matches!(p, Pick::Over(n) if *n == f.name))
        };
        let owned = |f: &VaultRead| {
            (0..self.plan.vaults.len()).any(|w| self.copy_of(w, f, view))
                || vault_seen(&f.sha, view).is_some()
        };
        let mut unknown = self.read_files();
        unknown.retain(|f| !picked(f) && !owned(f));
        if unknown.is_empty() {
            return Vec::new();
        }
        let beside = r.picks.iter().filter(|(v, p)| {
            *p == Pick::New && self.plan.vaults.get(*v).is_some_and(VaultPlan::found)
        });
        beside.map(|(v, _)| (*v, unknown.clone())).collect()
    }

    /// **Use {file} for {vault}** on the stick's card: the vault, chosen or known, is tried with
    /// this file, which is taken in when the stick is bound.
    pub(crate) fn use_beside(&mut self, v: usize, name: &Text, view: &View<'_>) {
        let beside = self.goes_beside(view);
        let shown = beside
            .iter()
            .find(|(w, _)| *w == v)
            .and_then(|(_, files)| files.iter().find(|f| f.name == *name));
        let Some(file) = shown.filter(|_| self.asks()) else {
            return;
        };
        if let Some(twin) = self.twin(file, view) {
            return self.refuse(Problem::TwoCopies(v, file.name.clone(), twin));
        }
        let sha = file.sha;
        if let Some(r) = self.live.reading.as_mut() {
            r.taking.push(v);
        }
        let known = self.plan.vaults.get(v).is_some_and(|p| p.salt.is_some());
        if !known {
            self.decline_others(v, Some(sha));
        }
        self.pick(v, Pick::Over(name.clone()));
        self.check_room(view);
    }

    /// The room the stick must have: each vault's length, twice where a file is replaced, a new
    /// vault's where none is known, and its other files where known.
    fn check_room(&mut self, view: &View<'_>) {
        let Some(r) = self.live.reading.as_ref() else {
            return;
        };
        let mut need = 0u64;
        for (v, pick) in &r.picks {
            let over = |f: &VaultRead| matches!(pick, Pick::Over(n) if *n == f.name);
            let len = match self.plan.vaults.get(*v).map_or(0, |p| p.len) {
                0 => r
                    .files
                    .iter()
                    .find(|(f, _)| over(f))
                    .map_or_else(crate::figures::new_vault_len, |(f, _)| f.len as u64),
                len => len as u64,
            };
            need += len * if matches!(pick, Pick::Over(_)) { 2 } else { 1 };
        }
        let files = self.slots.get(r.slot).map(|s| s.files.as_slice());
        for name in files.unwrap_or_default() {
            need += crate::write::outbox_len(name, view);
        }
        if let Some(free) = r.free
            && need > free
        {
            self.refuse(Problem::NoRoom(need, free));
        }
    }

    /// The stick read waits for the person to say it is its place's: a hold where it reads as a
    /// stick bound to another place, both empty, else a tap.
    pub(crate) fn confirms(&self) -> Option<Confirm> {
        if !self.asks() || self.unsettled().is_some() {
            return None;
        }
        let r = self.live.reading.as_ref()?;
        if r.space_pending || r.differs.is_some() {
            return None;
        }
        Some(match self.reads_as_bound(r) {
            Some(_) => Confirm::Hold,
            None => Confirm::Tap,
        })
    }

    /// The person said the stick read is its place's: what was read of it is kept, and each vault
    /// file chosen on it is put in Files. The stick then waits to be pulled.
    pub(crate) fn bind_stick(&mut self, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let mut fx = FlowFx::<BackupFlow>::none();
        let Some(confirm) = self.confirms().filter(|_| cx.view.facts.clean) else {
            return fx;
        };
        let at = cx.view.clock.checked();
        let Some(r) = self.live.reading.as_mut() else {
            return fx;
        };
        let slot = r.slot;
        let bound = Bound {
            label: r.label.clone(),
            make: r.make.clone(),
            serial: r.serial,
            listing: r.listing.clone(),
            vaults: r.files.iter().map(|(f, _)| f.clone()).collect(),
            free: r.free,
            at,
            confirm,
            picks: r.picks.clone(),
            declined: r.declined.clone(),
            boot: r.boot,
        };
        let (picks, taking) = (r.picks.clone(), core::mem::take(&mut r.taking));
        r.bound = true;
        r.first = !r.boot;
        let mut files = core::mem::take(&mut r.files).into_files();
        let Some(s) = self.slots.get_mut(slot) else {
            return fx;
        };
        let place = s.target.place().unwrap_or(0);
        s.bound = Some(bound);
        self.live.want = None;
        for (v, pick) in picks {
            let Pick::Over(name) = pick else {
                continue;
            };
            let found = self.plan.vaults.get(v).is_none_or(VaultPlan::found);
            if found && !taking.contains(&v) {
                continue;
            }
            let Some(n) = files.iter().position(|(f, _)| f.name == name) else {
                continue;
            };
            let (file, bytes) = files.swap_remove(n);
            fx = fx.and(self.take_in(v, place, slot, file, bytes, &cx.view));
        }
        fx
    }

    /// The stick's vault file goes into Files for vault `v`: its file, or, where the plan knows the
    /// vault, one tried beside the copy proved. The copy this flow took for it before goes.
    fn take_in(
        &mut self,
        v: usize,
        place: usize,
        slot: usize,
        file: VaultRead,
        bytes: Bytes,
        view: &View<'_>,
    ) -> FlowFx<BackupFlow> {
        let mut fx = FlowFx::<BackupFlow>::none();
        let id = vault_seen(&file.sha, view);
        let Some(vp) = self.plan.vaults.get(v) else {
            return fx;
        };
        // A known vault keeps its proved copy until the unlock proves this one.
        let tries = vp.salt.is_some() && id != vp.salt;
        let before = if tries {
            vp.trying.clone()
        } else {
            vp.file.clone().filter(|_| vp.from.is_some())
        };
        if let Some(old) = before.filter(|old| !self.used_elsewhere(v, old, tries)) {
            let inbox = view.session.inbox().iter();
            for f in inbox.filter(|f| f.name == old && view.vaults.file_sha(f.id) != Some(file.sha))
            {
                fx = fx.change(RemoveFile(f.id), (), |(), _| FlowMsg::Own(Own::Released));
            }
        }
        if let Some(vp) = self.plan.vaults.get_mut(v) {
            vp.existing = true;
            // Named again as the Inbox answers, which may have given it another (`vault_in_files`).
            if tries {
                vp.trying = Some(file.name.clone());
            } else {
                vp.file = Some(file.name.clone());
                vp.salt = id;
                vp.len = file.len;
                vp.from = Some((place, file.name.clone()));
            }
        }
        if tries {
            self.live.tried_from.retain(|(w, _, _)| *w != v);
            self.live.tried_from.push((v, slot, file.name.clone()));
        }
        self.live.taking_in.push(v);
        fx.change(
            PutInbox {
                name: file.name,
                bytes,
                scanned: false,
            },
            (v, tries),
            |(v, tries), done| {
                FlowMsg::Own(Own::VaultInFiles {
                    vault: v,
                    tries,
                    name: done.ok().map(|a| a.name),
                })
            },
        )
    }

    /// Whether another vault of the plan, or `v` itself where the file was only tried, uses the
    /// file of Files named `name`.
    fn used_elsewhere(&self, v: usize, name: &Text, tries: bool) -> bool {
        let uses = |p: &VaultPlan| p.file.as_ref() == Some(name) || p.trying.as_ref() == Some(name);
        let mut plan = self.plan.vaults.iter().enumerate();
        plan.any(|(w, p)| w != v && uses(p) || w == v && tries && p.file.as_ref() == Some(name))
    }

    /// The Inbox's answer to a vault file put there: the plan's vault is opened from it. One it did
    /// not take leaves the vault with no file, and the stick is asked for again.
    pub(crate) fn vault_in_files(&mut self, v: usize, tries: bool, name: Option<Text>) {
        let Some(at) = self.live.taking_in.iter().position(|w| *w == v) else {
            return;
        };
        self.live.taking_in.remove(at);
        let Some(vp) = self.plan.vaults.get_mut(v) else {
            return;
        };
        match name {
            Some(name) if tries => vp.trying = Some(name),
            Some(name) => vp.file = Some(name),
            None if tries => vp.trying = None,
            None => {
                *vp = VaultPlan {
                    existing: true,
                    ..VaultPlan::default()
                };
                let kept: Vec<usize> = (0..self.slots.len())
                    .filter(|&k| self.vaults_of(k).contains(&v))
                    .collect();
                for k in kept {
                    if let Some(s) = self.slots.get_mut(k) {
                        s.bound = None;
                    }
                }
            }
        }
    }

    /// The slot whose stick was just bound and is still in: its row says which pill to mark on it.
    /// Never the boot stick, which is Stick 1 already.
    pub(crate) fn to_mark(&self) -> Option<usize> {
        if !matches!(self.step, Step::Sticks | Step::Write) {
            return None;
        }
        let r = self.live.reading.as_ref()?;
        let bound = self.slots.get(r.slot).is_some_and(|s| s.bound.is_some());
        (r.first && !r.boot && bound && !self.boot_holds(r.slot)).then_some(r.slot)
    }

    /// Whether the vault files of the stick read are those it held when it was bound, but the ones
    /// this flow wrote or replaces (`own`): by SHA-256, not by name and length alone.
    pub(crate) fn same_vaults(&self, r: &Reading, b: &Bound, own: &[Text]) -> bool {
        let sealed: Vec<[u8; 32]> = self
            .vaults_of(r.slot)
            .iter()
            .filter_map(|&v| self.sealed_of(v).map(|s| s.sha))
            .collect();
        let mine = |f: &VaultRead| sealed.contains(&f.sha);
        // Each one read now is the one read then; one that is new is this flow's own.
        r.files.iter().all(|(f, _)| {
            mine(f)
                || match b.vaults.iter().find(|w| w.name == f.name) {
                    Some(was) => was.sha == f.sha,
                    None => crate::figures::own_name(own, &f.name),
                }
        })
    }
}
