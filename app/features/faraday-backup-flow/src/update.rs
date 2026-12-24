use faraday_kernel::{
    AtLock, Back, CancelOffer, Carried, Ctx, Ending, FactsChanged, FlowFx, FlowMsg, Loss, Losses,
    Notice, Onward, Public, Reach, StepFlow, Steps, View, Width,
};

use faraday_kernel::shared::Changed;
use faraday_kernel::vaults;

use crate::edit::{self, Gated};
use crate::flow::Dropped;
use crate::gone::OnStick;
use crate::holds::{HOLDS, Holds};
use crate::kept::{KEPT, Kept};
use crate::kind::Kind;
use crate::round_copy::FromCopy;
use crate::sealings::SealedFile;
use crate::{BackupFlow, Out, Own, Said, Stays, Step};

/// What a change of mode loses in a backup.
const KEY_NOT_WRITTEN: Loss = Loss::new("backup.key", |s| s.flow_loss_backup_key);

/// Why a step or a message is refused.
#[derive(Public)]
pub enum Refusal {
    /// A place keeps its stick: the flow keeps at least this many places.
    AtLeast(usize),
    /// A stick still waits to be read.
    Waiting,
    /// The made key would be left in no vault it was made in.
    KeyLost,
    /// Practice makes no GPG or Secure Boot key a person could take away (A32).
    Practice,
    /// The key is being made or written: the plan it goes into does not change under it.
    Making,
    /// No key is made before the self-test has passed (`Facts::may_load_keys`).
    SelfTest,
    /// No key is made with a stick in (`Facts::may_load_keys`).
    PullFirst,
    /// This vault is on no stick: Continue waits until a stick holds it or the Vaults count
    /// takes it away (`docs/STICK-SETUP.md` §2.5).
    OnNoStick(usize),
    /// A vault the plan uses is not open yet: every vault is unlocked first.
    UnlockFirst,
    /// A GPG key needs a name or an email.
    NameFirst,
}

/// The value an answered step shows in Your choices: counts only.
#[derive(Public)]
pub enum Answer {
    /// The places and the vaults the plan has.
    Where {
        /// How many places the plan has.
        places: usize,
        /// How many vaults the plan has.
        vaults: usize,
    },
    /// The sticks read and the sticks asked for.
    Sticks {
        /// How many sticks were read.
        bound: usize,
        /// How many sticks are asked for.
        of: usize,
    },
    /// The vaults the key goes in.
    Vaults(usize),
    /// The key is made.
    Made,
    /// The lock is done.
    Locked,
    /// The sticks written and the sticks asked for.
    Written {
        /// How many sticks were written.
        written: usize,
        /// How many sticks are asked for.
        of: usize,
    },
}

impl BackupFlow {
    /// The card shown: the one the person opened, else the step.
    pub(crate) fn shown(&self) -> Step {
        self.live.open.unwrap_or(self.step)
    }

    /// Whether the card's press draws the system's randomness: the Make card of a key the flow
    /// draws for (`docs/OWN-RANDOMNESS.md` §8.1 rows 7 and 8). Not while one is being made, in
    /// the round that copies a made key, or for a restore, which draws nothing.
    #[must_use]
    pub fn draws_at_press(&self) -> bool {
        self.shown() == Step::Make
            && !self.kind.is_wallet()
            && !self.made
            && !self.adding
            && !self.restoring()
            && !self.live.wait.live()
    }

    /// Opens the card for `step`, as the step itself.
    fn open_card(&mut self, step: Step) {
        self.live.open = Some(step);
    }
}

impl StepFlow for BackupFlow {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    const JOBS: &'static [faraday_kernel::JobKind] = crate::JOBS;

    /// A wallet's plan is the backup board, which runs full width; its other steps and every step
    /// of a key's backup stand in the column.
    fn reach(&self) -> Reach<Step> {
        if self.kind.is_wallet() {
            Reach::Wide(|s| match s {
                Step::Where => Width::Full,
                _ => Width::Column,
            })
        } else {
            Reach::Column
        }
    }

    fn held_in(&self, into: &mut faraday_kernel::shared::HeldFiles) {
        self.held_files_of(into);
        self.beside.iter().for_each(|f| f.held_files_of(into));
    }

    fn backups_in(&self, into: &mut faraday_kernel::shared::Backups) {
        self.say_backup(into);
        self.beside.iter().for_each(|f| f.say_backup(into));
    }

    /// A key made and not all written, here or beside, or a hold carried for one: a plain lock
    /// carries it, a lock that changes the mode does not (`HOLDS`, `KEPT`), so a move refuses.
    fn lost_by_move_in(&self) -> Losses {
        let waits = self.waiting() || self.beside.iter().any(BackupFlow::waiting);
        Losses::when(waits || !self.holds.is_empty(), KEY_NOT_WRITTEN)
    }

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: self.steps_list(),
            known: true,
        }
    }

    fn at(&self) -> Step {
        self.shown()
    }

    /// Each step's section of the Guide: the backup flow's own, and the page of what the flow
    /// makes where that has one (a restored GPG key, a set of Secure Boot keys), whose steps are
    /// the same seven.
    fn guide_part(&self, s: Step) -> Option<&'static str> {
        Some(match (self.kind, s) {
            (Kind::Gpg, Step::Where) => "gpg-restore.where",
            (Kind::Gpg, Step::Sticks) => "gpg-restore.sticks",
            (Kind::Gpg, Step::Vaults) => "gpg-restore.vaults",
            (Kind::Gpg, Step::Make) => "gpg-restore.make",
            (Kind::Gpg, Step::Lock) => "gpg-restore.lock",
            (Kind::Gpg, Step::Write) => "gpg-restore.write",
            (Kind::Gpg, Step::Done) => "gpg-restore.done",
            (Kind::SecureBoot, Step::Where) => "secure-boot-keys.where",
            (Kind::SecureBoot, Step::Sticks) => "secure-boot-keys.sticks",
            (Kind::SecureBoot, Step::Vaults) => "secure-boot-keys.vaults",
            (Kind::SecureBoot, Step::Make) => "secure-boot-keys.make",
            (Kind::SecureBoot, Step::Lock) => "secure-boot-keys.lock",
            (Kind::SecureBoot, Step::Write) => "secure-boot-keys.write",
            (Kind::SecureBoot, Step::Done) => "secure-boot-keys.done",
            (Kind::Wallet, Step::Where) => "backup-flow.where",
            (Kind::Wallet, Step::Sticks) => "backup-flow.sticks",
            (Kind::Wallet, Step::Vaults) => "backup-flow.vaults",
            (Kind::Wallet, Step::Make) => "backup-flow.make",
            (Kind::Wallet, Step::Lock) => "backup-flow.lock",
            (Kind::Wallet, Step::Write) => "backup-flow.write",
            (Kind::Wallet, Step::Done) => "backup-flow.done",
        })
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        if s >= self.step || !self.steps_list().contains(&s) {
            return None;
        }
        Some(match s {
            Step::Where => Answer::Where {
                places: self.plan.places.len(),
                vaults: self.plan.used_vaults().len(),
            },
            Step::Sticks => Answer::Sticks {
                bound: self.slots.iter().filter(|k| k.bound.is_some()).count(),
                of: self.slots.len(),
            },
            Step::Vaults => Answer::Vaults(self.plan.used_vaults().len()),
            Step::Make => Answer::Made,
            Step::Lock => Answer::Locked,
            Step::Write => {
                let (written, of) = self.written_of();
                Answer::Written { written, of }
            }
            Step::Done => return None,
        })
    }

    fn back_stop(&self) -> Option<Step> {
        None
    }

    /// A write under way: Back, Open and Cancel wait for it (pulling the stick is the way out),
    /// but not while a vault's name taken waits for the person: **Overwrite** is the step's hold
    /// and going back is the way out of it (F203).
    fn running(&self) -> bool {
        self.live
            .writing
            .as_ref()
            .is_some_and(|w| w.taken.is_none())
    }

    fn begun(&self) -> bool {
        self.made || self.step != Step::Where || self.slots.iter().any(|s| s.bound.is_some())
    }

    /// None once the key is made: such a flow ends only by finishing, so a Cancel never leaves a
    /// key held that no backup is to release, nor one its vaults say is backed up and no stick has
    /// (`main`'s `cancel_offered`; `docs/FLOWS.md`, "Cancel").
    fn cancel(&self) -> CancelOffer {
        if self.made {
            CancelOffer::NotOffered
        } else {
            CancelOffer::Now
        }
    }

    /// The flows a lock carried, the one that was on screen shown and the others beside it; none
    /// carried (or none that reads) is a flow at Where as a GPG key's. A flow that did not read
    /// is dropped, and one notice says so. A begun flow that was on screen, not left, opens on its
    /// step (BACKUP-FLOW §5, "After a lock").
    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (BackupFlow, FlowFx<BackupFlow>) {
        let sealed = SealedFile::at_lock(&cx.view);
        let (flow, dropped) = carried
            .take::<Kept>(KEPT)
            .map_or((None, 0), |k| k.flow(&sealed, cx.compute));
        let mut fx = if dropped > 0 {
            FlowFx::<BackupFlow>::none().note(Said::Dropped)
        } else {
            FlowFx::<BackupFlow>::none()
        };
        if flow.as_ref().is_some_and(|f| f.on_screen && f.begun()) {
            fx = fx.out(Out::Open);
        }
        let mut flow = flow.unwrap_or_else(|| BackupFlow::new(Kind::Gpg));
        if let Some(holds) = carried.take::<Holds>(HOLDS) {
            flow.take_holds(holds);
        }
        // What a wallet's round fills is worked out again: only the plan is kept.
        flow.round_again(cx.compute);
        for f in &mut flow.beside {
            f.round_again(cx.compute);
        }
        // The lines of a restore are asked for again after a lock.
        flow.restore_ready();
        flow.board_follow(cx);
        // A stick already in when the flow comes back at Write is read as one put in.
        let read = flow.sticks_at_write(cx);
        (flow, fx.and(read))
    }

    fn onward(&self, view: &View<'_>) -> Onward<Refusal> {
        match self.shown() {
            Step::Where => {
                // The check `forward` makes (a wallet may keep nothing on a stick).
                Onward::of(self.where_refusal())
            }
            // An earlier card of the flow, looked at again, has none: the step's own moves on.
            // A session still holding what was made or typed brings in no stick.
            Step::Sticks if !view.facts.clean => Onward::Refused(Refusal::Waiting),
            Step::Sticks if self.step != Step::Sticks => Onward::Hidden,
            Step::Sticks => Onward::of(self.sticks_refusal()),
            // The Lock card of the step itself locks; one looked at again has none.
            Step::Lock if self.step == Step::Lock => Onward::Ready,
            Step::Lock => Onward::Hidden,
            // Write: every stick written moves on; a vault's name taken waits for **Overwrite**,
            // and a stick checked for **This is {stick}** or its hold; else a stick is waited for.
            Step::Write if self.step == Step::Write && self.all_written() => Onward::Ready,
            Step::Write if self.step != Step::Write => Onward::Hidden,
            Step::Write if self.overwritable().is_some() || self.awaiting().is_some() => {
                Onward::Ready
            }
            // The Vaults card of the step itself goes on once every vault the plan uses is open;
            // one looked at again has none.
            Step::Vaults if self.step != Step::Vaults => Onward::Hidden,
            Step::Vaults => Onward::of(self.vaults_refusal()),
            // A wallet's keys are made by Make a new wallet: its Make card waits, but in the round,
            // which copies them.
            Step::Make if self.kind.is_wallet() && !self.adding => {
                Onward::Refused(Refusal::Waiting)
            }
            // The Make card of the step makes the key, or copies it in the round; one looked at
            // again has none.
            Step::Make if self.step != Step::Make => Onward::Hidden,
            // **Restore the key** is drawn once every line is checked; until then what stands in
            // its way whatever is typed is said.
            Step::Make if self.lines_missing() => match self.make_barred(view) {
                Some(why) => Onward::Refused(why),
                None => Onward::Hidden,
            },
            Step::Make => Onward::of(self.make_refusal(view)),
            // Else Write waits for a stick.
            Step::Write => Onward::Refused(Refusal::Waiting),
            Step::Done if self.all_written() => Onward::Ready,
            Step::Done => Onward::Hidden,
        }
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<BackupFlow>, Refusal> {
        // Pressed on the flow's own page: shown again after another page was (Set the time), so a
        // lock brings it back.
        self.on_screen = true;
        let fx = FlowFx::<BackupFlow>::none();
        match self.shown() {
            Step::Where => {
                if !self.continue_plan() {
                    return Err(self
                        .where_refusal()
                        .unwrap_or(Refusal::AtLeast(self.kind.min_places())));
                }
                self.leave_board();
                self.board_follow(cx);
                self.open_card(self.step);
                Ok(fx)
            }
            Step::Sticks => {
                // Only the card of the step itself moves the flow on; an earlier one is looked at.
                if self.step != Step::Sticks || !cx.view.facts.clean {
                    return Err(Refusal::Waiting);
                }
                if let Some(why) = self.sticks_refusal() {
                    return Err(why);
                }
                self.step = self.next_after(Step::Sticks);
                self.live.enter();
                self.open_card(self.step);
                // Sent as the press is, so that it waits for the stick as the press does.
                Ok(match self.first_to_make(&cx.view) {
                    Some(v) => fx.then(FlowMsg::Own(Own::Create(v))),
                    None => fx,
                })
            }
            // **Lock and write**: the lock is asked of the session; the step does not change
            // here, the carry moves it on to Write (`reset_for_lock`). A wallet's holds are this
            // flow's first, in the vault a round added too.
            Step::Lock if self.step == Step::Lock && self.kind.is_wallet() => {
                Ok(self.holds_to_flow(cx))
            }
            Step::Lock if self.step == Step::Lock => Ok(fx.out(Out::LockAndWrite)),
            Step::Lock => Err(Refusal::Waiting),
            Step::Done => Ok(fx.out(Ending::Finished.into())),
            Step::Write if self.step != Step::Write => Err(Refusal::Waiting),
            Step::Write if self.all_written() => {
                self.step = Step::Done;
                self.live.enter();
                self.live.ignored.clear();
                self.open_card(Step::Done);
                Ok(fx.and(self.written_to_files(&cx.view)))
            }
            Step::Write if self.overwritable().is_some() => Ok(self.overwrite(cx)),
            Step::Write if self.awaiting().is_some() => Ok(self.confirm_stick(cx)),
            // Every vault the plan uses is open: the key is made next.
            Step::Vaults => {
                if self.step != Step::Vaults {
                    return Err(Refusal::Waiting);
                }
                if let Some(why) = self.vaults_refusal() {
                    return Err(why);
                }
                self.step = self.next_after(Step::Vaults);
                self.live.enter();
                self.open_card(self.step);
                Ok(fx)
            }
            // **Make the key**, or the round's **Copy the key**: the key goes into every vault of
            // the plan, all or none, and the flow goes on to the lock once it is in.
            Step::Make if !self.kind.is_wallet() || self.adding => self.make(cx),
            // A wallet's keys are made by Make a new wallet: until they move the flow on, Continue
            // waits; Write waits for a stick.
            Step::Make | Step::Write => Err(Refusal::Waiting),
        }
    }

    fn back(&mut self) -> Back {
        // Back and Escape over Check it later's dialog put it away and stay.
        if self.live.later_ask.take().is_some() {
            return Back::Stepped;
        }
        // Back from a vault's name taken: no more of the stick's files are written (F203).
        if self.back_from_taken() {
            return Back::Stepped;
        }
        let list = self.steps_list();
        let here = list.iter().position(|s| *s == self.shown());
        match here
            .and_then(|h| h.checked_sub(1))
            .and_then(|p| list.get(p))
        {
            Some(&prev) => {
                self.open_card(prev);
                Back::Stepped
            }
            None => Back::Leave,
        }
    }

    /// A row of Your choices: the card of a step the flow has reached opens.
    fn open(&mut self, s: Step) -> bool {
        if s <= self.step && self.steps_list().contains(&s) {
            self.on_screen = true;
            self.open_card(s);
            true
        } else {
            false
        }
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let done = self.all_done();
        let fx = self.take(m, cx);
        self.board_follow(cx);
        fx.and(self.release_done(&done, cx))
    }

    /// A page left keeps the flow and what was typed until a lock (A13); a lock no longer opens
    /// the flow (its way in resumes it). A vault the vault owner closed is no longer open for the
    /// Vaults card.
    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        match n {
            Notice::Left => {
                self.on_screen = false;
                self.leave_board();
                self.board_follow(cx);
            }
            // The sticks changed: at Write, the stick put in is read, or a stick pulled stops
            // its write (BACKUP-FLOW §4.6).
            Notice::Facts(FactsChanged::Sticks) => return self.sticks_at_write(cx),
            Notice::Shared(Changed::Vaults(vaults::Changed::Closed(id))) => {
                self.closed_one(*id, cx);
                return self.stick_again(cx);
            }
            Notice::Shared(Changed::Vaults(vaults::Changed::Opened(id))) => {
                self.vault_opened(*id, &cx.view);
                for f in &mut self.beside {
                    f.vault_opened(*id, &cx.view);
                }
            }
            Notice::Shared(Changed::Vaults(vaults::Changed::Edited(id))) => {
                self.vault_edited(*id, &cx.view);
                for f in &mut self.beside {
                    f.vault_edited(*id, &cx.view);
                }
            }
            Notice::Shared(Changed::Vaults(vaults::Changed::MovedIn(id, name))) => {
                if let Some(salt) = cx.view.vaults.open().vault_id(*id) {
                    self.moved_in(salt, name);
                    for f in &mut self.beside {
                        f.moved_in(salt, name);
                    }
                }
            }
            Notice::LockStopped => {
                self.making_stopped();
                self.restore_ready();
            }
            _ => {}
        }
        FlowFx::<BackupFlow>::none()
    }

    /// The person ended the flow: the codex32 string offered to be typed in place goes, here and
    /// in the flows beside, and so does a vault's passphrase being typed; a lock no longer opens
    /// the flow.
    fn discard(&mut self) {
        self.forget_typed();
        self.live.pass = None;
        self.live.opening = None;
        self.on_screen = false;
    }

    /// While a key is made the plan it goes into does not change (on `main` it is made in one
    /// step, with no press between), and Enter in the Make card's fields is refused as Make is.
    /// In Practice the flow opens and its Make is refused (`make_refusal`; DEMO §4).
    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        match m {
            // It only shows the plan.
            Own::ChangePlan => None,
            Own::EntryKey(typed) => self.enter_refusal(typed, view),
            Own::Line(_) => self.live.wait.live().then_some(Refusal::Making),
            Own::ScanPaperkey => self.make_barred(view),
            m => (self.live.wait.live() && gated(m) == Gated::PlanPress).then_some(Refusal::Making),
        }
    }

    /// The flow cancelled is gone: the flows beside it and the holds stay, and its way in begins
    /// a new one.
    fn cancelled(&mut self) -> Ending {
        AtLock::at_lock(&mut self.live);
        self.cancel_shown();
        Ending::Cancelled
    }

    /// At a lock the flow resumes on the card its step leaves it at. The flow itself is encoded by
    /// the kept state (`kept.rs`).
    fn carry(&mut self, into: &mut Carried) {
        self.reset_for_lock();
        for f in &mut self.beside {
            f.reset_for_lock();
            f.on_screen = false;
        }
        let mut all: Vec<&BackupFlow> = vec![&*self];
        all.extend(self.beside.iter());
        let holds = self.holds_to_carry();
        if !holds.0.is_empty() {
            into.put(HOLDS, &holds);
        }
        into.put(KEPT, &Kept::of(&all));
    }
}

impl BackupFlow {
    /// One of the flow's own messages, taken.
    fn take(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        // The Write step's stick: its read, its files' writes and the answers to them.
        let m = match m {
            Own::Room { stick, room } => return self.room(&stick, room, cx),
            Own::Took { stick, name, bytes } => return self.took(stick, name, bytes),
            Own::Hashed {
                stick,
                name,
                bytes,
                sha,
            } => return self.hashed(stick, name, bytes, sha, cx),
            Own::Wrote { stick, name, how } => return self.wrote(stick, name, how, cx),
            Own::ReadBack { stick, name, bytes } => return self.read_back(stick, name, bytes, cx),
            Own::CodesBack { stick, name, read } => return self.codes_back(stick, name, read, cx),
            Own::BackChecked { stick, name, same } => {
                return self.back_checked(stick, name, same, cx);
            }
            Own::SaveBeside => return self.save_beside(cx),
            other => other,
        };
        let fx = FlowFx::<BackupFlow>::none();
        // Back up's Lock and write: the wallet's flow takes its checklist and the lock follows at
        // once, as the flow's own Lock card asks it (no Lock sheet: the checklist was the lists).
        if let Own::Wallet(handed) = m {
            if self.live.writing.is_some() {
                return fx;
            }
            return if self.take_wallet(*handed, cx.compute) {
                self.holds_to_flow(cx)
            } else {
                fx.note(Said::PastLock)
            };
        }
        // The holds are this flow's and the open vaults say so: they may be sealed.
        if matches!(m, Own::HoldsTaken) {
            return if self.made && self.step == Step::Lock {
                fx.out(Out::LockAndWrite)
            } else {
                fx
            };
        }
        if matches!(m, Own::FromCopy) {
            return match self.typed_back(&cx.view) {
                Some(FromCopy::Key(form)) => {
                    fx.out(Out::AddKey(form.map(faraday_forms::Form::code)))
                }
                Some(FromCopy::String(string)) => fx.out(Out::TypeString(string)),
                None => fx,
            };
        }
        if matches!(m, Own::StringKept) {
            // Kept for the copy of a wallet that stopped for it, and for no other flow's.
            return if self.waits_for_string() {
                self.copy_on(cx)
            } else {
                FlowFx::<BackupFlow>::none()
            };
        }
        if let Own::Plan { checksum, to } = m {
            let was = self.step;
            let taken = self.flow_past_lock(&checksum).map(|flow| {
                flow.wallet_plan(&to, cx.compute)
                    .map(|()| flow.plan_now(&checksum))
            });
            return match taken {
                Some(Ok(now)) => {
                    if self.step != was {
                        self.open_card(self.step);
                    }
                    now.into_iter().fold(fx, |fx, out| fx.out(out))
                }
                Some(Err(why)) => fx.note(Said::Stays(why)),
                // Back up left open while the backup it shows was finished.
                None if self.finished(&checksum) => fx.note(Said::Stays(Stays::Done)),
                None => fx,
            };
        }
        // Back up begun on a wallet: the marks this wallet's flow carried across its lock go back
        // to it where the flow is past the lock; nothing here changes, under a write too.
        if let Own::BackUpBegun {
            wallet,
            checksum,
            same,
        } = m
        {
            let Some(marks) = self.carried_marks(&checksum, &same) else {
                return fx;
            };
            let fx = fx.out(Out::MarksKept {
                wallet,
                marks: Box::new(marks),
            });
            let now = self.flow_past_lock(&checksum);
            let now = now.and_then(|flow| flow.plan_now(&checksum));
            return now.into_iter().fold(fx, |fx, out| fx.out(out));
        }
        if let Own::PublicMade {
            checksum,
            name,
            sha,
        } = m
        {
            self.public_made(&checksum, &name, sha);
            return fx;
        }
        // A way in always shows the page; under a write it changes nothing.
        if let Own::Begin(kind) = m {
            if self.live.writing.is_none() {
                self.begin(kind);
            }
            return fx.out(Out::Open);
        }
        if let Own::Resume(kind, id) = &m {
            if self.live.writing.is_none() && !self.resume(*kind, id) {
                return fx;
            }
            return fx.out(Out::Open);
        }
        if let Own::ResumeHeld(fingerprint) = &m {
            if self.live.writing.is_none() && !self.resume_held(*fingerprint) {
                return fx;
            }
            return fx.out(Out::Open);
        }
        if let Own::ShowLeft(wallet) = m {
            // A write under way stays on show.
            if self.live.writing.is_none() {
                self.show_left(wallet);
            }
            return fx.out(Out::Open);
        }
        // A copy gone from its stick is a fact, not a press: taken whatever the step and under a
        // write, here and in the flows beside, with one note where a written slot is undone.
        let gone = match &m {
            Own::Deleted {
                stick,
                label,
                serial,
                name,
            } => Some((stick, label, *serial, Some(name))),
            Own::Emptied {
                stick,
                label,
                serial,
            } => Some((stick, label, *serial, None)),
            _ => None,
        };
        if let Some((stick, label, serial, name)) = gone {
            let on = OnStick {
                stick: &stick.0,
                label,
                serial,
            };
            return if self.copies_gone(&on, name) {
                fx.note(Said::CopyGone)
            } else {
                fx
            };
        }
        // The plan does not change under a write; nothing of it is acted on until the stick is
        // pulled or the write is done. Nor under a key's making (`refuses`).
        if edit::ignored_while_writing(self.live.writing.is_some(), gated(&m)) {
            return fx;
        }
        // A press `main` ignores is ignored: the `Declined` says why, and nothing is shown.
        let dropped = match m {
            Own::Destroyed(p) => self.remove_place(p),
            Own::PublicAt(p) => {
                self.public_at(p);
                Ok(Dropped::default())
            }
            Own::VaultExisting(v) => {
                self.toggle_existing(v);
                Ok(Dropped::default())
            }
            Own::Want(s) => {
                self.want(s);
                Ok(Dropped::default())
            }
            Own::AskLater(s) => {
                self.ask_later(s);
                Ok(Dropped::default())
            }
            Own::PutOff => {
                self.put_off_asked();
                Ok(Dropped::default())
            }
            Own::LaterCancel => {
                self.live.later_ask = None;
                Ok(Dropped::default())
            }
            Own::SheetClose => {
                self.live.stick_sheet = None;
                Ok(Dropped::default())
            }
            Own::Board(press) => return self.board_press(*press, cx),
            Own::ChangePlan => {
                self.open_card(Step::Where);
                Ok(Dropped::default())
            }
            Own::Restore(file) => return self.choose_restore(file),
            Own::RestoreRead(ticket, read) => return self.restore_read(ticket, read),
            Own::Line(line) => {
                self.line(line, cx);
                Ok(Dropped::default())
            }
            Own::ScanPaperkey => return self.scan_paperkey(),
            Own::ShowVault(id) => {
                let vaults = cx.view.vaults;
                return match (vaults.source_of(id), vaults.name_of(id)) {
                    (Some(file), Some(name)) => fx.out(Out::ShowVault(file, name.clone())),
                    _ => fx,
                };
            }
            Own::UnlockDone(v) => {
                let file = self
                    .done_file(v, &cx.view)
                    .filter(|_| self.shown() == Step::Done);
                return match (file, self.key_mark()) {
                    (Some((file, name)), Some(key)) => fx.out(Out::KeyPage(file, name, key)),
                    _ => fx,
                };
            }
            Own::PaperkeyScanned(text) => {
                self.paperkey_scanned(&text, &cx.view);
                Ok(Dropped::default())
            }
            // Taken above.
            Own::Begin(_)
            | Own::Resume(..)
            | Own::ResumeHeld(_)
            | Own::ShowLeft(_)
            | Own::Wallet(_)
            | Own::Plan { .. }
            | Own::BackUpBegun { .. }
            | Own::FromCopy
            | Own::StringKept
            | Own::PublicMade { .. }
            | Own::Deleted { .. }
            | Own::Emptied { .. }
            | Own::Room { .. }
            | Own::Took { .. }
            | Own::Hashed { .. }
            | Own::Wrote { .. }
            | Own::ReadBack { .. }
            | Own::CodesBack { .. }
            | Own::BackChecked { .. }
            | Own::SaveBeside
            | Own::Released
            | Own::HoldsTaken
            | Own::LetGo => Ok(Dropped::default()),
            Own::Vaults(more) => self.layout_edit(|pl, r| crate::layout::vaults(pl, r, more)),
            Own::Sticks(more) => self.layout_edit(|pl, r| crate::layout::sticks(pl, r, more)),
            Own::Chip(v, p) => {
                self.chip(v, p);
                Ok(Dropped::default())
            }
            Own::PutOn(p, copy) => self.put_chip(p, copy),
            Own::TakeOff(p, v) => self.layout_edit(|pl, r| crate::layout::take_off(pl, r, p, v)),
            Own::UseBoot(k) => {
                self.use_boot(k, crate::figures::boot_data_in(&cx.view));
                Ok(Dropped::default())
            }
            Own::UseAnother => {
                self.use_another();
                Ok(Dropped::default())
            }
            Own::UseFile(v, file) => {
                self.use_file(v, file, &cx.view);
                Ok(Dropped::default())
            }
            Own::Open(v) => {
                self.open_vault(v);
                Ok(Dropped::default())
            }
            Own::Pass(p) => {
                self.pass_press(p, cx);
                Ok(Dropped::default())
            }
            Own::NoPassphrase(v) => {
                self.no_passphrase(v);
                Ok(Dropped::default())
            }
            Own::BesideIt(v) => {
                self.new_beside(v);
                Ok(Dropped::default())
            }
            Own::AnotherStick(v) => {
                self.another_stick(v);
                Ok(Dropped::default())
            }
            Own::Unlocked(v, answer) => {
                self.unlocked(v, answer, &cx.view);
                Ok(Dropped::default())
            }
            Own::Entry(e, at) => {
                self.entry(e, at, cx);
                Ok(Dropped::default())
            }
            Own::Term(years) => {
                self.choose_term(years);
                Ok(Dropped::default())
            }
            Own::PublicPut(ticket, done) => return self.public_put(ticket, done, &cx.view),
            // Each answers with the unlock it asks the vault owner for, where it asks one.
            Own::Unlock(v) => return self.unlock(v, cx),
            Own::Create(v) => return self.create_vault(v),
            Own::VaultMade(v, made) => {
                self.vault_made(v, made);
                Ok(Dropped::default())
            }
            Own::Key(key) => return self.pass_key(key, cx),
            // Each answers with the next ask of the key's making, where there is one.
            Own::EntryKey(key) => return self.entry_key(key, cx),
            Own::Drew(ticket, drew) => return self.drew(ticket, drew, &cx.view),
            Own::Made(ticket, made) => return self.made_key(ticket, *made),
            Own::Put(ticket, put) => return self.put_answered(ticket, put, &cx.view),
            Own::Keep(press) => return self.keep_press(press, cx),
            Own::Copied(ticket, done) => return self.copied(ticket, *done, cx),
            Own::DescriptionRead(ticket, read) => return self.description_read(ticket, read),
            Own::KeysMade(ticket, made) => return self.keys_made(ticket, *made),
        };
        match dropped {
            Ok(dropped) => fx.and(self.let_go(dropped, &cx.view)),
            Err(_) => fx,
        }
    }

    /// The card after `s` in the cards the flow draws.
    fn next_after(&self, s: Step) -> Step {
        let list = self.steps_list();
        list.iter()
            .position(|x| *x == s)
            .and_then(|i| list.get(i + 1))
            .copied()
            .unwrap_or(Step::Done)
    }
}

impl BackupFlow {
    /// Why Continue on the plan's card waits: a vault on no stick first, then too few places.
    pub(crate) fn where_refusal(&self) -> Option<Refusal> {
        if let Some(v) = self.on_no_stick() {
            return Some(Refusal::OnNoStick(v));
        }
        (!edit::can_continue(&self.plan, self.kind))
            .then_some(Refusal::AtLeast(self.kind.min_places()))
    }

    /// Why no card before the key is made goes on with the plan as it is now: it may have changed
    /// since its own Continue, and the card gone on from been opened in Your choices.
    pub(crate) fn plan_short(&self) -> Option<Refusal> {
        if self.made {
            None
        } else {
            self.where_refusal()
        }
    }

    /// Why Bring in the sticks waits.
    fn sticks_refusal(&self) -> Option<Refusal> {
        self.plan_short()
            .or_else(|| (!self.sticks_ready()).then_some(Refusal::Waiting))
    }

    /// Why the Vaults card waits.
    fn vaults_refusal(&self) -> Option<Refusal> {
        self.plan_short()
            .or_else(|| (!self.vaults_open()).then_some(Refusal::UnlockFirst))
    }
}

/// Whether `m` changes the plan, or goes on from its card: what a write under way ignores and a
/// key's making refuses.
fn gated(m: &Own) -> Gated {
    match m {
        Own::Want(_)
        | Own::AskLater(_)
        | Own::PutOff
        | Own::LaterCancel
        | Own::Keep(_)
        | Own::SheetClose
        | Own::UseAnother
        | Own::Begin(_)
        | Own::Resume(..)
        | Own::ResumeHeld(_)
        | Own::ShowLeft(_)
        | Own::Restore(_)
        | Own::RestoreRead(..)
        | Own::Line(_)
        | Own::ScanPaperkey
        | Own::PaperkeyScanned(_)
        | Own::ShowVault(_)
        | Own::UnlockDone(_)
        | Own::Wallet(_)
        | Own::Plan { .. }
        | Own::BackUpBegun { .. }
        | Own::PublicMade { .. }
        | Own::Deleted { .. }
        | Own::Emptied { .. }
        | Own::Room { .. }
        | Own::Took { .. }
        | Own::Hashed { .. }
        | Own::Wrote { .. }
        | Own::ReadBack { .. }
        | Own::CodesBack { .. }
        | Own::BackChecked { .. }
        | Own::SaveBeside
        | Own::UseBoot(_)
        | Own::Released
        | Own::HoldsTaken
        | Own::LetGo
        | Own::Pass(_)
        | Own::Key(_)
        | Own::Unlocked(..)
        | Own::VaultMade(..)
        | Own::Entry(..)
        | Own::EntryKey(_)
        | Own::Term(_)
        | Own::Drew(..)
        | Own::Made(..)
        | Own::Put(..)
        | Own::Copied(..)
        | Own::DescriptionRead(..)
        | Own::KeysMade(..)
        | Own::PublicPut(..) => Gated::Other,
        Own::Vaults(_)
        | Own::Sticks(_)
        | Own::Chip(..)
        | Own::PutOn(..)
        | Own::TakeOff(..)
        | Own::UseFile(..)
        | Own::Open(_)
        | Own::Unlock(_)
        | Own::Create(_)
        | Own::NoPassphrase(_)
        | Own::BesideIt(_)
        | Own::AnotherStick(_)
        | Own::FromCopy
        | Own::StringKept
        | Own::Board(_)
        | Own::Destroyed(_)
        | Own::PublicAt(_)
        | Own::VaultExisting(_)
        | Own::ChangePlan => Gated::PlanPress,
    }
}
