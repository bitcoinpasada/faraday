//! One backup flow: what it makes, where it is, its plan, its sticks and what the key is known by.
//!
//! The slot-level half of the Where card's rules lives here: the pure edits of the plan are
//! `edit.rs`; what an edit leaves for the slots (a place's slot goes, its public files go to the
//! first slot left, the vaults renumber) is done by the methods below, in the order `main` does it.

use faraday_kernel::AtLock;
use faraday_text::Text;

use crate::edit::{self, Declined, PlaceSlots, Rules};
use crate::holds::Hold;
use crate::kind::{Kind, Step};
use crate::live::Live;
use crate::plan::{Plan, PublicOn, Target, VaultPlan};
use crate::sticks::{Sealed, Slot, Subject};
use crate::wallet::WalletPart;

/// One flow.
#[derive(AtLock)]
pub struct BackupFlow {
    /// What it makes.
    #[lock(public)]
    pub(crate) kind: Kind,
    /// Where it is.
    #[lock(public)]
    pub(crate) step: Step,
    /// The plan.
    #[lock(public)]
    pub(crate) plan: Plan,
    /// Each stick, in order.
    #[lock(public)]
    pub(crate) slots: Vec<Slot>,
    /// The key is made and is in the vaults, in memory or sealed.
    #[lock(public)]
    pub(crate) made: bool,
    /// The vaults the key is in, by plan index.
    #[lock(public)]
    pub(crate) made_in: Vec<usize>,
    /// What the key is known by.
    #[lock(public)]
    pub(crate) subject: Option<Subject>,
    /// What each vault was sealed as.
    #[lock(public)]
    pub(crate) sealing: Vec<Sealed>,
    /// The key's public files made with it (the Outbox names): written to the stick of the place
    /// the plan names.
    #[lock(public)]
    pub(crate) public: Vec<Text>,
    /// The extra round for a vault added after the key was made.
    #[lock(public)]
    pub(crate) adding: bool,
    /// The flow was on screen when it was last kept.
    #[lock(public)]
    pub(crate) on_screen: bool,
    /// The flow sets up the vaults of a wallet whose keys are not made yet: a vault at a place
    /// each, which the plan's answers do not draw.
    #[lock(public)]
    pub(crate) setup: bool,
    /// A wallet's part, as `main` kept it across a lock: its shape, its answers, the keys it holds
    /// back, what its vaults were sealed with. A wallet flow always has one.
    #[lock(public)]
    pub(crate) wallet: Option<WalletPart>,
    /// The public key the flow restores a GPG key for, from its paperkey; none for a key made.
    #[lock(public)]
    pub(crate) restore: Option<faraday_paperkey::RestoreFrom>,
    /// The other flows in progress, kept beside the one shown and carried with it.
    #[lock(typed)]
    pub(crate) beside: Vec<BackupFlow>,
    /// Keys that waited for their backup when the last lock came and whose flow did not read:
    /// carried on until a flow of theirs reads (`holds.rs`).
    #[lock(public)]
    pub(crate) holds: Vec<Hold>,
    /// The screen's state and the secrets the flow holds: wiped at a lock.
    #[lock(typed)]
    pub(crate) live: Live,
}

/// What the flow's plan edits leave for the vault owner: the vaults no place keeps any more
/// (`BackupFlow::let_go`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Dropped {
    /// Each vault dropped, by its number before the plan renumbered, with what the plan knew of
    /// it (its salt names the open vault).
    pub vaults: Vec<(usize, VaultPlan)>,
}

impl BackupFlow {
    /// Whether the flow on show is one Tools begins (a GPG key's or Secure Boot keys'), whose way
    /// back with nothing before it is Tools.
    #[must_use]
    pub fn on_tools(&self) -> bool {
        !self.kind.is_wallet()
    }

    /// Whether a flow of this kind is in progress and has not made its key, on show or beside the
    /// one that is (`main`'s `flows.resumable`): its tile opens it.
    #[must_use]
    pub fn resumable(&self, kind: Kind) -> bool {
        use faraday_kernel::StepFlow;
        core::iter::once(self)
            .chain(self.beside.iter())
            .any(|f| f.resumes(kind) && f.begun())
    }

    /// How many flows in progress this one and those beside it are, a wallet's apart from a GPG
    /// key's or Secure Boot keys' (a destination's count, `docs/FLOWS.md`, "Flows in progress"): the first
    /// number under Wallets, the second under Tools.
    #[must_use]
    pub fn begun_by_tab(&self) -> (usize, usize) {
        use faraday_kernel::StepFlow;
        core::iter::once(self)
            .chain(self.beside.iter())
            .filter(|f| f.begun())
            .fold((0, 0), |(wallet, tool), f| {
                if f.kind.is_wallet() {
                    (wallet + 1, tool)
                } else {
                    (wallet, tool + 1)
                }
            })
    }

    /// The codex32 string offered to be typed in place is wiped, in this flow and in the flows
    /// beside it (the page is left, A13).
    pub(crate) fn forget_typed(&mut self) {
        self.live.wish = None;
        for other in &mut self.beside {
            other.forget_typed();
        }
    }

    /// A new flow at Where with `kind`'s own plan.
    pub(crate) fn new(kind: Kind) -> BackupFlow {
        BackupFlow::with_plan(kind, Plan::key_default())
    }

    /// A new flow at Where with this plan.
    pub(crate) fn with_plan(kind: Kind, plan: Plan) -> BackupFlow {
        let mut f = BackupFlow {
            kind,
            step: Step::Where,
            plan,
            slots: Vec::new(),
            made: false,
            made_in: Vec::new(),
            subject: None,
            sealing: Vec::new(),
            public: Vec::new(),
            adding: false,
            on_screen: true,
            setup: false,
            wallet: kind.is_wallet().then(WalletPart::blank),
            restore: None,
            beside: Vec::new(),
            holds: Vec::new(),
            live: Live::default(),
        };
        f.sync_slots();
        f
    }

    /// Whether `kind`'s way in resumes this flow: only until its key is made (`main`'s
    /// `resumable`), as one that made its key is opened from that key's page; never a
    /// restore's, which its public key opens.
    fn resumes(&self, kind: Kind) -> bool {
        self.kind == kind && !self.made && self.restore.is_none()
    }

    /// A way in to a flow of `kind`: the flow shown if that way in resumes it, else one
    /// beside it resumes swapped in, else a new one (in place of a shown flow not begun,
    /// or with the shown one moved beside). The flow shown is on screen.
    pub(crate) fn begin(&mut self, kind: Kind) {
        if !self.resumes(kind) {
            let fresh = match self.beside.iter().position(|f| f.resumes(kind)) {
                Some(at) => self.beside.remove(at),
                None => BackupFlow::new(kind),
            };
            self.swap_in(fresh);
        }
        self.on_screen = true;
    }

    /// **Continue the backup** and **Back up first** on a key's page: the flow of the key of `kind`
    /// known by `id` is the one shown, on its step (`main`'s `flow_resume_selected`). False, and
    /// nothing changes, where no flow here made it.
    pub(crate) fn resume(&mut self, kind: Kind, id: &[u8]) -> bool {
        let is = |f: &BackupFlow| f.is_key(kind, id);
        if !is(self) {
            let Some(at) = self.beside.iter().position(is) else {
                return false;
            };
            let found = self.beside.remove(at);
            self.swap_in(found);
        }
        self.on_screen = true;
        true
    }

    /// `next` becomes the flow shown; the one left goes beside it where it was begun.
    pub(crate) fn swap_in(&mut self, next: BackupFlow) {
        let mut shown = core::mem::replace(self, next);
        // The tickets go on from the flow left, so a late answer of its own making is taken
        // by no other flow's; what it waited for is given up.
        self.live.wait = shown.live.wait.carry();
        shown.live.asked = None;
        self.live.chosen = shown.live.chosen.carry();
        // The lines typed for the restore left are wiped; the one shown asks for its own.
        shown.live.restoring = None;
        self.restore_ready();
        self.beside = core::mem::take(&mut shown.beside);
        self.holds = core::mem::take(&mut shown.holds);
        if faraday_kernel::StepFlow::begun(&shown) {
            shown.on_screen = false;
            self.beside.push(shown);
        }
    }

    /// The flow shown is cancelled: a new one of its kind, not begun, takes its place, with the
    /// flows beside it and the holds.
    pub(crate) fn cancel_shown(&mut self) {
        let mut fresh = BackupFlow::new(self.kind);
        fresh.beside = core::mem::take(&mut self.beside);
        fresh.holds = core::mem::take(&mut self.holds);
        fresh.on_screen = self.on_screen;
        // A key still being made for the flow cancelled comes to no one, and wipes.
        fresh.live.wait = self.live.wait.carry();
        fresh.live.chosen = self.live.chosen.carry();
        *self = fresh;
    }

    /// A flow that sets up `count` new vaults for a wallet whose keys are not made yet: it starts
    /// at Bring in the sticks with a stick for each vault and asks nothing about places.
    pub(crate) fn new_setup(count: usize) -> BackupFlow {
        let plan = Plan {
            places: (0..count).map(|v| vec![v]).collect(),
            vaults: vec![VaultPlan::default(); count],
            ..Plan::default()
        };
        let mut f = BackupFlow::with_plan(Kind::Wallet, plan);
        f.setup = true;
        f.step = Step::Sticks;
        f
    }

    /// The slots follow the plan: a stick per place that keeps one (or per vault of a place that
    /// keeps several apart), in order, then the extras. A slot whose place left goes, and its
    /// files go to the first stick.
    ///
    /// Not here: the exception for a wallet's seed file, which leaves the plan with its stick
    /// (the wallet part, `faraday-backup`).
    pub(crate) fn sync_slots(&mut self) {
        if self.plan.public_at >= self.plan.places.len() {
            self.plan.public_at = 0;
        }
        let want = self.plan.place_targets();
        let extras = self.plan.extra_targets();
        let mut orphaned: Vec<Text> = Vec::new();
        self.slots.retain(|s| {
            let keep = match s.target {
                Target::Place(_) | Target::PlaceVault(..) | Target::Another(_, Some(_), _) => {
                    want.contains(&s.target)
                }
                Target::Files
                | Target::Public
                | Target::PlaceFiles(_)
                | Target::Another(_, None, _) => extras.contains(&s.target),
            };
            if !keep {
                orphaned.extend(s.files.iter().cloned());
            }
            keep
        });
        for t in want.into_iter().chain(extras) {
            if !self.slots.iter().any(|s| s.target == t) {
                let at = self
                    .slots
                    .iter()
                    .position(|s| s.target.key() > t.key())
                    .unwrap_or(self.slots.len());
                self.slots.insert(at, Slot::new(t));
            }
        }
        if !orphaned.is_empty()
            && let Some(first) = self.slots.first_mut()
        {
            for n in orphaned {
                if !first.files.contains(&n) {
                    first.files.push(n);
                }
            }
        }
    }

    /// The slots of place `p`.
    pub(crate) fn slots_at(&self, p: usize) -> Vec<usize> {
        (0..self.slots.len())
            .filter(|&k| self.slots[k].target.place() == Some(p))
            .collect()
    }

    /// The slot that carries the key's public files: the stick of files or the stick of public
    /// files where the plan says so, else the stick of the place the plan names for them, else
    /// that place's first stick, else the first.
    pub(crate) fn public_slot(&self) -> Option<usize> {
        let by = |t: Target| self.slots.iter().position(|s| s.target == t);
        match self.plan.public_on {
            PublicOn::Files => return by(Target::Files),
            PublicOn::Own => return by(Target::Public),
            PublicOn::Place => {}
        }
        if let Some(k) = self
            .plan
            .public_stick
            .filter(|t| t.place().or(t.files_place()) == Some(self.plan.public_at))
            .and_then(by)
        {
            return Some(k);
        }
        self.slots_at(self.plan.public_at)
            .first()
            .copied()
            .or(if self.slots.is_empty() { None } else { Some(0) })
    }

    /// How many sticks are written, and how many there are.
    pub(crate) fn written_of(&self) -> (usize, usize) {
        (
            self.slots.iter().filter(|s| s.written.is_some()).count(),
            self.slots.len(),
        )
    }

    /// Slot `k` is held by the stick the machine started from: read from it, or chosen for it
    /// with **Use the boot stick**.
    pub(crate) fn boot_holds(&self, k: usize) -> bool {
        self.slots
            .get(k)
            .is_some_and(|s| s.boot || s.bound.as_ref().is_some_and(|b| b.boot))
    }

    /// The number of slot `k`'s stick, as its pill and every line naming it read: 1 where the boot
    /// stick holds it, else from 2 in slot order, skipping the slots the boot stick holds.
    pub(crate) fn stick_number(&self, k: usize) -> usize {
        if self.boot_holds(k) {
            return 1;
        }
        2 + (0..k).filter(|&j| !self.boot_holds(j)).count()
    }

    /// How many of the slots are sticks of their own: the boot stick's not counted.
    pub(crate) fn own_sticks(&self) -> usize {
        (0..self.slots.len())
            .filter(|&k| !self.boot_holds(k))
            .count()
    }

    /// Every stick the plan gives the key is written.
    pub(crate) fn all_written(&self) -> bool {
        self.made && !self.slots.is_empty() && self.slots.iter().all(|s| s.written.is_some())
    }

    /// The key is made and waiting for its writes: signing waits. A GPG key restored from its
    /// paperkey signs at once: its paperkey exists (`docs/GPG-PAPERKEY.md` §4.6).
    pub(crate) fn waiting(&self) -> bool {
        self.made && !self.all_written() && self.restore.is_none()
    }

    /// The files this flow keeps in Files for its writes, once its key is made and until it is
    /// done: the vaults' files as sealed, the key's public files and each stick's other files.
    /// They are listed on the visit as in the backup and are not ticked (`main`'s
    /// `in_the_backup`). Names only; nothing is copied past the call.
    pub(crate) fn held_files_of(&self, into: &mut faraday_kernel::shared::HeldFiles) {
        if !self.made || self.step == Step::Done {
            return;
        }
        let sealed = self.sealing.iter().map(|s| &*s.name);
        let public = self.public.iter().map(|n| &**n);
        let slots = self.slots.iter().flat_map(|s| s.files.iter().map(|n| &**n));
        sealed.chain(public).chain(slots).for_each(|n| into.add(n));
    }

    /// The files the write of `slot` carries beyond its own: a Secure Boot key's enrolment files
    /// go in the last write, once every other stick is written.
    pub(crate) fn last_write_files(&self, slot: usize) -> Vec<Text> {
        if self.kind == Kind::SecureBoot
            && self
                .slots
                .iter()
                .enumerate()
                .all(|(k, s)| k == slot || s.written.is_some())
        {
            self.public.clone()
        } else {
            Vec::new()
        }
    }

    /// The vaults the stick of `slot` keeps.
    pub(crate) fn vaults_of(&self, slot: usize) -> Vec<usize> {
        match self.slots.get(slot).map(|s| s.target) {
            Some(Target::Place(p)) => match self.plan.places.get(p) {
                Some(vs) if vs.len() == 1 && !self.plan.together.contains(&p) => {
                    self.plan.stick_vaults(p, 0)
                }
                Some(vs) => vs.clone(),
                None => Vec::new(),
            },
            Some(Target::PlaceVault(p, v)) => self.plan.nth_stick_vaults(p, v, 0),
            Some(Target::Another(p, Some(v), n)) => self.plan.nth_stick_vaults(p, v, n),
            _ => Vec::new(),
        }
    }

    /// Which copy of vault `v` the stick of `slot` takes: 0 the first. The sticks that carry it
    /// are its copies in slot order.
    pub(crate) fn copy_number(&self, v: usize, slot: usize) -> usize {
        if self
            .slots
            .get(slot)
            .and_then(|s| s.target.place())
            .is_none()
        {
            return 0;
        }
        (0..slot.min(self.slots.len()))
            .filter(|&k| self.vaults_of(k).contains(&v))
            .count()
    }

    /// The sealing of vault `v` the writes use: the last made.
    pub(crate) fn sealed_of(&self, v: usize) -> Option<&Sealed> {
        self.sealing.iter().rev().find(|s| s.vault == v)
    }

    /// Plan vault `v` was sealed with the key: its sealing is known, or it is a wallet's vault
    /// that Back up's Lock and write handed over, which the lock it asked sealed (the bytes are
    /// read when its stick is written).
    pub(crate) fn vault_sealed(&self, v: usize) -> bool {
        // A vault whose contents changed since is not the one sealed: it left `made_in`.
        self.sealed_of(v).is_some()
            || self.made_in.contains(&v)
                && self
                    .wallet
                    .as_ref()
                    .is_some_and(|w| w.sealed.iter().any(|(u, _)| *u == v))
    }

    /// The cards the flow draws: a card a plan skips is not drawn and not counted. A plan with no
    /// stick has no Bring in the sticks, Lock or Write; a plan that uses no vault has no Vaults;
    /// the setup of a wallet's vaults is Bring in the sticks and Vaults.
    pub(crate) fn steps_list(&self) -> Vec<Step> {
        if self.setup {
            return vec![Step::Sticks, Step::Vaults];
        }
        Step::ALL
            .iter()
            .copied()
            .filter(|s| {
                !self.slots.is_empty() || !matches!(s, Step::Sticks | Step::Lock | Step::Write)
            })
            .filter(|s| !(*s == Step::Vaults && self.plan.used_vaults().is_empty()))
            .collect()
    }

    /// Enters card `step`: what the last card left on screen goes.
    pub(crate) fn goto(&mut self, step: Step) {
        self.step = step;
        self.live.enter();
    }

    /// Where the flow resumes after a lock: Lock goes to Write (Vaults if adding); Make goes to
    /// Write if made and not adding, else Vaults; a made flow at Write whose used vaults lack a
    /// sealed copy goes to Vaults with `adding` set; Write with no slots goes to Done.
    pub(crate) fn reset_for_lock(&mut self) {
        let was_write = self.step == Step::Write;
        self.step = match self.step {
            Step::Lock if self.adding => Step::Vaults,
            Step::Lock => Step::Write,
            Step::Make if self.made && !self.adding => Step::Write,
            Step::Make => Step::Vaults,
            s => s,
        };
        if self.made
            && was_write
            && !self
                .plan
                .used_vaults()
                .into_iter()
                .all(|v| self.vault_sealed(v))
        {
            self.step = Step::Vaults;
            self.adding = true;
        }
        if self.step == Step::Write && self.slots.is_empty() {
            self.step = Step::Done;
        }
    }

    // ---- the Where card ----

    /// What the rules read of the slots: each place's.
    fn place_slots(&self) -> Vec<PlaceSlots> {
        (0..self.plan.places.len())
            .map(|p| {
                let at = self.slots_at(p);
                PlaceSlots {
                    has_slots: !at.is_empty(),
                    written: at.iter().any(|&k| self.slots[k].written.is_some()),
                }
            })
            .collect()
    }

    /// Whether `edit`, tried on a copy of the plan, is declined because the made key would be left
    /// in no vault it was made in: the Where card draws that press refused.
    pub(crate) fn would_lose_key(
        &self,
        edit: impl FnOnce(&mut Plan, &Rules<'_>) -> Result<edit::Edit, Declined>,
    ) -> bool {
        let places = self.place_slots();
        let rules = Rules {
            kind: self.kind,
            made: self.made,
            made_in: &self.made_in,
            places: &places,
        };
        let mut plan = self.plan.clone();
        matches!(edit(&mut plan, &rules), Err(Declined::KeyLost))
    }

    /// What a Sticks and vaults edit would answer, tried on a copy of the plan: the card offers a
    /// press only where its edit is taken.
    pub(crate) fn layout_answer(
        &self,
        edit: impl FnOnce(&mut Plan, &Rules<'_>) -> Result<edit::Edit, Declined>,
    ) -> Result<(), Declined> {
        let places = self.place_slots();
        let rules = Rules {
            kind: self.kind,
            made: self.made,
            made_in: &self.made_in,
            places: &places,
        };
        let mut plan = self.plan.clone();
        edit(&mut plan, &rules).map(|_| ())
    }

    /// Settles an edit that may have left vaults no place keeps: the plan renumbers, and what
    /// refers to a vault follows it (the vaults the key is in, the sealings, each stick's picks).
    /// What the session closes is told by the return.
    fn settle(&mut self, edit: edit::Edit) -> Dropped {
        let dropped: Vec<(usize, VaultPlan)> = edit
            .dropped
            .iter()
            .filter_map(|&v| self.plan.vaults.get(v).map(|p| (v, p.clone())))
            .collect();
        let Some(done) = edit::settle(&mut self.plan, self.kind) else {
            return Dropped::default();
        };
        let renum = |v: usize| done.renumbered(v);
        self.made_in = self.made_in.iter().filter_map(|&v| renum(v)).collect();
        self.sealing = self
            .sealing
            .iter()
            .filter_map(|s| {
                renum(s.vault).map(|v| Sealed {
                    vault: v,
                    ..s.clone()
                })
            })
            .collect();
        for s in &mut self.slots {
            if let Some(b) = s.bound.as_mut() {
                b.picks = b
                    .picks
                    .iter()
                    .filter_map(|(v, p)| renum(*v).map(|n| (n, p.clone())))
                    .collect();
                b.declined = b.declined.iter().filter_map(|&v| renum(v)).collect();
            }
        }
        Dropped { vaults: dropped }
    }

    /// Add a place, keeping the first vault in use.
    pub(crate) fn add_place(&mut self) -> Result<(), Declined> {
        edit::add_place(&mut self.plan, self.kind)?;
        self.sync_slots();
        Ok(())
    }

    /// Takes place `p` out of the plan: before its write at once, after it only as "I destroyed
    /// this copy". Its slots go, the places after it move up, its files go to the first slot left.
    pub(crate) fn remove_place(&mut self, p: usize, destroyed: bool) -> Result<Dropped, Declined> {
        let places = self.place_slots();
        let rules = Rules {
            kind: self.kind,
            made: self.made,
            made_in: &self.made_in,
            places: &places,
        };
        let edit = edit::remove_place(&mut self.plan, &rules, p, destroyed)?;
        let mut orphaned: Vec<Text> = Vec::new();
        let old = core::mem::take(&mut self.slots);
        for mut s in old {
            match s.target.after_removing(p) {
                Some(t) => {
                    s.target = t;
                    self.slots.push(s);
                }
                None => orphaned.extend(s.files),
            }
        }
        // The public files go to the first stick that is left; with none left they are not
        // attached.
        orphaned.retain(|n| !self.slots.iter().any(|s| s.files.contains(n)));
        if let Some(first) = self.slots.first_mut() {
            first.files.extend(orphaned);
        }
        self.live.reading = None;
        let dropped = self.settle(edit);
        self.sync_slots();
        Ok(dropped)
    }

    /// Place `p` keeps vault `v`'s stick alone.
    pub(crate) fn place_vault(&mut self, p: usize, v: usize) -> Result<Dropped, Declined> {
        let places = self.place_slots();
        let rules = Rules {
            kind: self.kind,
            made: self.made,
            made_in: &self.made_in,
            places: &places,
        };
        let edit = edit::place_vault(&mut self.plan, &rules, p, v)?;
        self.live.reading = None;
        let dropped = self.settle(edit);
        self.sync_slots();
        Ok(dropped)
    }

    /// Place `p` also keeps the stick of vault `v`, or stops.
    pub(crate) fn also_vault(&mut self, p: usize, v: usize) -> Result<Dropped, Declined> {
        let places = self.place_slots();
        let rules = Rules {
            kind: self.kind,
            made: self.made,
            made_in: &self.made_in,
            places: &places,
        };
        let edit = edit::also_vault(&mut self.plan, &rules, p, v)?;
        self.live.reading = None;
        let dropped = self.settle(edit);
        self.sync_slots();
        Ok(dropped)
    }

    /// **One stick for both**: a place that keeps several vaults keeps them on one stick, or on
    /// one each.
    pub(crate) fn together(&mut self, p: usize) -> Result<(), Declined> {
        let places = self.place_slots();
        let rules = Rules {
            kind: self.kind,
            made: self.made,
            made_in: &self.made_in,
            places: &places,
        };
        edit::together(&mut self.plan, &rules, p)?;
        self.live.reading = None;
        self.sync_slots();
        Ok(())
    }

    /// A Sticks and vaults edit (`layout.rs`): the plan changes, the slots follow, and a chip
    /// chosen is let go. Nothing is tidied: a vault on no stick stays on the list. The vault the
    /// Vaults count took away goes from what refers to it and is told to the session.
    pub(crate) fn layout_edit(
        &mut self,
        edit: impl FnOnce(&mut Plan, &Rules<'_>) -> Result<edit::Edit, Declined>,
    ) -> Result<Dropped, Declined> {
        let places = self.place_slots();
        let rules = Rules {
            kind: self.kind,
            made: self.made,
            made_in: &self.made_in,
            places: &places,
        };
        let before = self.plan.vaults.len();
        let last = self.plan.vaults.last().cloned();
        edit(&mut self.plan, &rules)?;
        self.live.reading = None;
        self.live.chip = None;
        let mut dropped = Dropped::default();
        if self.plan.vaults.len() < before
            && let Some(vp) = last
        {
            let v = before - 1;
            self.made_in.retain(|&u| u != v);
            self.sealing.retain(|s| s.vault != v);
            for s in &mut self.slots {
                if let Some(b) = s.bound.as_mut() {
                    b.picks.retain(|(u, _)| *u != v);
                    b.declined.retain(|&u| u != v);
                }
            }
            dropped.vaults.push((v, vp));
        }
        self.sync_slots();
        Ok(dropped)
    }

    /// A vault chip pressed on the Sticks and vaults card: chosen to place, or let go where it
    /// was the one chosen. A vault the plan lacks is not chosen.
    pub(crate) fn chip(&mut self, v: usize, on: Option<usize>) {
        self.live.chip = if self.live.chip == Some((v, on)) || v >= self.plan.vaults.len() {
            None
        } else {
            Some((v, on))
        };
    }

    /// The chip chosen goes on stick `p`: from the list it is put there; from a stick it is
    /// copied there (`copy`) or moved there. Nothing with no chip chosen.
    pub(crate) fn put_chip(&mut self, p: usize, copy: bool) -> Result<Dropped, Declined> {
        match self.live.chip {
            Some((v, Some(from))) if !copy => {
                self.layout_edit(|pl, r| crate::layout::move_to(pl, r, from, p, v))
            }
            Some((v, _)) => self.layout_edit(|pl, r| crate::layout::put_on(pl, r, p, v)),
            None => Err(Declined::NoSuch),
        }
    }

    /// The first vault on no stick of a key's plan: Continue waits for it (`docs/STICK-SETUP.md`
    /// §2.5). A wallet's vaults are its map's.
    pub(crate) fn on_no_stick(&self) -> Option<usize> {
        if self.kind.is_wallet() {
            return None;
        }
        let used = self.plan.used_vaults();
        (0..self.plan.vaults.len()).find(|v| !used.contains(v))
    }

    /// Continue on the card: from Where on to Bring in the sticks; from a later card after a
    /// change, to what the change asks for. Refused (silently, as `main`) below the fewest places.
    ///
    /// A wallet's own change after the key is made (its sealed marks) is `wallet_plan`'s.
    pub(crate) fn continue_plan(&mut self) -> bool {
        self.sync_slots();
        if !edit::can_continue(&self.plan, self.kind) || self.on_no_stick().is_some() {
            return false;
        }
        if self.step == Step::Where {
            self.step = Step::Sticks;
        } else if self.made {
            self.made_plan_changed(true);
        } else if self
            .slots
            .iter()
            .any(|s| s.target.place().is_some() && s.bound.is_none())
        {
            self.step = Step::Sticks;
        } else if !self.kind.is_wallet() && self.step > Step::Vaults && !self.vaults_open() {
            // A vault come into the plan since is unlocked on the Vaults card, which Make waits for.
            self.step = Step::Vaults;
        }
        true
    }

    /// A plan changed after the key was made: a vault the plan has and the key is not in starts
    /// the round that puts it in, at Bring in the sticks where its stick has to be read first.
    /// With `advance`, a flow that has not reached the writes goes on to the lock.
    pub(crate) fn made_plan_changed(&mut self, advance: bool) {
        let missing: Vec<usize> = self
            .plan
            .used_vaults()
            .into_iter()
            .filter(|v| !self.made_in.contains(v))
            .collect();
        if !missing.is_empty() {
            self.adding = true;
            let bind = (0..self.slots.len()).any(|s| {
                self.slots[s].bound.is_none()
                    && self.vaults_of(s).iter().any(|&v| {
                        missing.contains(&v)
                            && self
                                .plan
                                .vaults
                                .get(v)
                                .is_some_and(|p| p.existing && !p.found())
                    })
            });
            self.step = if bind { Step::Sticks } else { Step::Vaults };
        } else if advance && self.step < Step::Write && self.step != Step::Lock {
            self.step = Step::Lock;
        }
    }
}
