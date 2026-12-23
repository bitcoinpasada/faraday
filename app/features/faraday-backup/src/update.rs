use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FlowFx, Notice, Onward, Public, Reach, ScanFor,
    StepFlow, Steps, View, Width,
};
use faraday_plan::sets;
use faraday_plan::xor::Xor;
use faraday_plan::{Answers, Item};

use crate::checklist::Title;
use crate::codex32::{C32Onward, SetAction};
use crate::kef::KefOnward;
use crate::state::Stage;
use crate::{BackUp, Out, Own};

/// The flow's steps, in order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// The plan: its questions and the board come with their port; Make the checklist ends it.
    Plan,
    /// The checklist, with its items under it.
    Checklist,
    /// The card of this item.
    Item(Item),
}

impl Step {
    /// The plan is the backup board and runs full width; the rest stand in the column.
    fn width(self) -> Width {
        match self {
            Step::Plan => Width::Full,
            Step::Checklist | Step::Item(_) => Width::Column,
        }
    }
}

/// Why a step or a message is refused.
#[derive(Public)]
pub enum Refusal {
    /// The wallet is not loaded.
    NoWallet,
    /// The item is not on the checklist.
    NotListed,
    /// The item waits for the one before it that is not done.
    Waits(Title),
    /// On, from an item that is not done.
    NotDone,
    /// Done, with items left.
    ItemsLeft,
    /// A key of the plan is kept nowhere: the line says which (`faraday-plan`'s own words).
    KeptNowhere(faraday_text::Text),
    /// A vault of the plan holds no seed.
    EmptyVault,
    /// The plan keeps this file on a stick and Faraday does not write it there yet: the file as the
    /// plan names it.
    FileNotWritten(faraday_text::Text),
    /// A file the plan keeps on a stick could not be made: the file as the plan names it.
    FileNotMade(faraday_text::Text),
    /// The plan keeps this codex32 string on a stick and this session does not hold it: its share index
    /// and its set's identifier.
    StringNotHere(faraday_text::Text, faraday_text::Text),
    /// A stick of the plan carries nothing.
    EmptyStick,
    /// The plan keeps this file of a seed on the stick of files and the seed's key is not loaded.
    FileNeedsKey(faraday_text::Text),
    /// The key has a set of Seed XOR parts and the plan has no old set it could keep, or no
    /// room for another: new parts are not made until some old parts are destroyed.
    NoMoreOldParts,
    /// The flow is past its lock: paper and files stay as made.
    FilesAfterLock,
    /// Practice makes no string of a set and no Seed XOR parts: it is an online computer.
    Practice,
    /// Add a share, Replace, Rotate the set and their Make with no vault open: the set's new
    /// strings are kept only in the plan a vault keeps (the session does not record a set made
    /// yet), so none is made that a lock would forget.
    SetNeedsVault,
    /// A vault keeps the wallet's plan for the other key order, which the wallet does not read: a
    /// Make would be lost with the plan, so none is made.
    OtherKeyOrder,
    /// Lock and write while the open vaults keep different copies of the wallet's plan: the plan
    /// is kept in each vault that keeps it, and no stick is written from one copy while another
    /// says otherwise.
    PlansDiffer,
    /// A string typed back differs from the one of its place the key here has.
    StringDiffers,
    /// Lock and write while a vault of the plan is not open, or is the open vault another of the
    /// plan's is: each is sealed by the lock, as a vault of its own.
    UnlockFirst,
    /// Lock and write once the backup is past its lock: its writes come first.
    PastLock,
    /// Lock and write while the plan's vault of this number no longer holds all the plan puts in
    /// it: its item is to do again.
    VaultLacks(usize),
    /// Save into while the open vault is the plan's vault of this number already.
    VaultTaken(usize),
    /// Save into while the open vault, of this name, holds a seed or a passphrase only another vault
    /// of the plan is to hold.
    VaultHoldsAnothers(faraday_text::Text),
    /// Lock and write while the plan's vault of this number holds what the plan keeps out of it.
    VaultHolds(usize),
    /// The plan was not written into the open vaults: nothing is changed in any of them.
    PlanNotSaved(faraday_kernel::vaults::PlanRefusal),
    /// A vault item's Save into with no vault open.
    NoVaultOpen,
    /// A vault item's Save into stopped: the vault's name and why.
    VaultNotSaved(faraday_kernel::vaults::BackupRefused),
    /// Make the code with the two passphrases typed differently.
    KefPassphrasesDiffer,
    /// Make the code with a passphrase Faraday does not write a code under (none, or not 1 to 200
    /// printable ASCII characters).
    KefPassphrase,
    /// Check my code's Check with no passphrase typed.
    KefCheckEmpty,
    /// **I wrote them down** on the quick paper backup before the seed was shown.
    SeedNotShown,
    /// **Krux code** on the quick paper backup for a seed no Krux code is made of: 12 or 24
    /// words of the English list (`docs/KEF.md` §6).
    KefNotOffered,
    /// A count, an id or a version in the Krux code's options no code is made with.
    KefOptions(faraday_present::kef_options::Problem),
}

/// Where an item stands, as its row of Your choices shows it.
#[derive(Public)]
pub enum ItemState {
    /// Done.
    Done,
    /// It waits for the first item not done.
    After(Title),
    /// Next to do, or reachable.
    ToDo,
}

/// The value an answered step shows in Your choices.
#[derive(Public)]
pub enum Answer {
    /// The checklist's row: items done of the items on it.
    Count {
        /// Items done on the checklist.
        done: usize,
        /// Items on the checklist.
        of: usize,
    },
    /// An item's row.
    Item(ItemState),
}

impl StepFlow for BackUp {
    type Step = Step;
    const REACH: Reach<Step> = Reach::Wide(Step::width);
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    /// The Krux code item's seal and Check my code's open, whose busy line the container draws.
    const JOBS: &'static [faraday_kernel::JobKind] = &[
        faraday_kernel::JobKind("session.kef_open"),
        faraday_kernel::JobKind("session.kef_seal"),
        crate::files::MAKE,
    ];

    fn steps(&self) -> Steps<Step> {
        // The quick paper backup's screens: the copy, the Krux code where it was added, the end.
        if self.quick().is_some() {
            let kef = self.quick_has_kef().then_some(Step::Item(Item::KefCode(0)));
            return Steps {
                list: std::iter::once(Step::Item(Item::Copy(0)))
                    .chain(kef)
                    .chain(std::iter::once(Step::Checklist))
                    .collect(),
                known: true,
            };
        }
        match self.stage() {
            Stage::Plan => Steps {
                list: vec![Step::Plan],
                known: false,
            },
            // The checklist is the first card; each item is a step of its own after it.
            Stage::Checklist => Steps {
                list: std::iter::once(Step::Checklist)
                    .chain(self.rows().iter().map(|r| Step::Item(r.item)))
                    .collect(),
                known: true,
            },
        }
    }

    fn at(&self) -> Step {
        match (self.stage(), self.open_row()) {
            (Stage::Plan, _) => Step::Plan,
            (Stage::Checklist, None) => Step::Checklist,
            (Stage::Checklist, Some(n)) => match self.rows().get(n) {
                Some(r) => Step::Item(r.item),
                None => Step::Checklist,
            },
        }
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        // The quick paper backup's screens answer nothing: its checklist is not shown.
        if self.stage() != Stage::Checklist || self.quick().is_some() {
            return None;
        }
        match s {
            Step::Checklist => Some(Answer::Count {
                done: self.rows().iter().filter(|r| r.done).count(),
                of: self.rows().len(),
            }),
            Step::Item(item) => {
                let n = self.index_of(item)?;
                let state = if self.rows()[n].done {
                    ItemState::Done
                } else if !self.reachable(n) {
                    ItemState::After(self.rows()[self.waiting()?].title.clone())
                } else {
                    ItemState::ToDo
                };
                Some(Answer::Item(state))
            }
            Step::Plan => None,
        }
    }

    fn back_stop(&self) -> Option<Step> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        self.wallet().is_some()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::NotOffered
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (BackUp, FlowFx<BackUp>) {
        (BackUp::new(), FlowFx::<BackUp>::none())
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<BackUp>, Refusal> {
        if let Some(went) = self.quick_forward(cx) {
            return went;
        }
        match (self.stage(), self.open_row()) {
            (Stage::Plan, _) => self.make_checklist(cx),
            (Stage::Checklist, Some(n)) => {
                let item = self.rows().get(n).map(|r| r.item);
                if let Some(Item::Codex32(i)) = item {
                    match self.c32_onward(i) {
                        C32Onward::Counted => return Ok(self.set_action(SetAction::Counted, cx)),
                        C32Onward::Typed => return Ok(self.c32_next(cx)),
                        C32Onward::Item => {}
                    }
                }
                // Make the code, and Compare, are the Krux code item's Continue (and Enter).
                if matches!(item, Some(Item::KefCode(_)))
                    && self.kef_onward() != Some(KefOnward::Item)
                {
                    if let Some(why) = self.kef_refusal(&cx.view) {
                        return Err(why);
                    }
                    return Ok(self.kef_forward(cx));
                }
                // Write to sticks' Continue (and Enter) is Lock and write.
                if let Some(Item::Sticks) = item {
                    // One already under way, its files not all in the Outbox yet, goes on.
                    if self.putting() {
                        return Ok(FlowFx::<BackUp>::none());
                    }
                    // The files the plan asks for now, looked for again: an item whose file went,
                    // or is not the plan's any more, is to do again.
                    self.files_reread(cx);
                    return self.lock_press(cx);
                }
                // Make it and Make them are the sheets' and the public files' Continue (and
                // Enter) until the item is done.
                if let Some(it @ (Item::Sheets | Item::PublicFiles)) = item
                    && !self.rows().get(n).is_some_and(|r| r.done)
                {
                    return self.make_files(it, cx);
                }
                // Make is the seeds' files' Continue (and Enter) until the item is done: each
                // press offers the next seed's file to the Secret out sheet.
                if let Some(Item::SeedFiles) = item
                    && !self.rows().get(n).is_some_and(|r| r.done)
                {
                    return self.make_seed_file(cx);
                }
                // Save into is a vault item's Continue (and Enter) until it is done.
                if let Some(Item::Vault(v)) = item
                    && !self.rows().get(n).is_some_and(|r| r.done)
                {
                    return self.vault_save(v, cx);
                }
                // Check my copy, and a passphrase's Compare, are a copy item's Continue (and
                // Enter) until it is done.
                if let Some(of) = self.open_copy()
                    && !self.rows().get(n).is_some_and(|r| r.done)
                {
                    self.copy_forward(of, cx);
                    let fx = self.dating_fx(cx).and(self.quick_settle(cx));
                    return Ok(fx.and(self.release_on_paper(cx)));
                }
                self.next(item.ok_or(Refusal::NotListed)?)?;
                Ok(self.release_on_paper(cx))
            }
            (Stage::Checklist, None) if self.all_done() => {
                Ok(FlowFx::<BackUp>::none().out(self.finished()))
            }
            (Stage::Checklist, None) => Err(self.end_refusal().unwrap_or(Refusal::ItemsLeft)),
        }
    }

    fn onward(&self, view: &View<'_>) -> Onward<Refusal> {
        // I wrote them down waits for the seed shown; Next and Done go on once the item is.
        if self.quick_onward() {
            return Onward::of(self.quick_wrote_refusal());
        }
        match (self.stage(), self.open_row()) {
            (Stage::Plan, _) => Onward::of(self.checklist_refusal()),
            (Stage::Checklist, Some(n)) => match self.rows().get(n).map(|r| r.item) {
                // A string typed back and the old strings counted are settled by the item's own
                // card, through this Continue (`forward`).
                Some(Item::Codex32(i)) if self.c32_onward(i) != C32Onward::Item => Onward::Ready,
                Some(Item::KefCode(_)) if self.kef().working() => Onward::Hidden,
                Some(Item::KefCode(_)) if self.kef_onward() != Some(KefOnward::Item) => {
                    Onward::of(self.kef_refusal(view))
                }
                Some(item) if self.copy_onward(item) => Onward::Ready,
                // Lock and write waits for every other item.
                Some(Item::Sticks) => Onward::of(self.lock_refusal(view)),
                // Make it waits for the files being made.
                Some(item @ (Item::Sheets | Item::PublicFiles | Item::SeedFiles))
                    if !self.rows().get(n).is_some_and(|r| r.done) =>
                {
                    if crate::files::making(view) {
                        Onward::Hidden
                    } else {
                        Onward::of(self.files_refusal(item, view))
                    }
                }
                // Save into waits for a vault to be open, and for the answer to the last.
                Some(Item::Vault(v)) if !self.rows().get(n).is_some_and(|r| r.done) => {
                    if self.vault_saving() {
                        Onward::Hidden
                    } else {
                        Onward::of(self.vault_refusal(v, view))
                    }
                }
                // The words are compared as the last is typed: the check has no Continue.
                Some(Item::Copy(i)) if self.copy().check(crate::copy::Of::Words(i)).is_some() => {
                    Onward::Hidden
                }
                Some(item) => Onward::of(self.next_refusal(item)),
                None => Onward::Hidden,
            },
            // The rows are choices; the backup ends once every one is done.
            (Stage::Checklist, None) if self.all_done() => Onward::Ready,
            (Stage::Checklist, None) => self.end_refusal().map_or(Onward::Hidden, Onward::Refused),
        }
    }

    fn back(&mut self) -> Back {
        // The quick paper backup's screens are one card each: Back leaves, and Continue the
        // backup opens the screen left (`docs/BACKUP-FLOW.md` §19.7).
        if self.quick().is_some() {
            return Back::Leave;
        }
        if self.open_row().is_some() {
            self.set_open(None);
            return Back::Stepped;
        }
        Back::Leave
    }

    fn open(&mut self, s: Step) -> bool {
        if self.stage() != Stage::Checklist || self.quick().is_some() {
            return false;
        }
        match s {
            Step::Checklist => {
                self.set_open(None);
                true
            }
            Step::Item(item) => match self.index_of(item).filter(|&n| self.reachable(n)) {
                Some(n) => {
                    self.set_open(Some(n));
                    true
                }
                None => false,
            },
            Step::Plan => false,
        }
    }

    fn row_refusal(&self, s: Step) -> Option<Refusal> {
        match s {
            Step::Item(item) => self.open_refusal(item),
            Step::Plan | Step::Checklist => None,
        }
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let before = self.answers().clone();
        // Past the lock the plan is the flow's: any other message that changes it sends the change
        // there.
        let theirs = self.past_lock()
            && !Self::begins(&m)
            && !matches!(m, Own::PlanNow(_) | Own::PastLock(_));
        // A save already out when the message came (not one the message itself sent).
        let waiting = self.save_waiting();
        // A copy matched and known by its place is dated in the plan's notes.
        let fx = self.own_step(m, cx).and(self.dating_fx(cx));
        // The quick paper backup follows the copy: its screen, and its match's marks.
        self.quick_follow();
        let fx = fx.and(self.quick_settle(cx));
        // Every item but Write to sticks done: a key kept only on paper is released.
        let fx = fx.and(self.release_on_paper(cx));
        // A codex32 string on show is only the one at hand.
        self.codex_mut().settle();
        if theirs && self.begun() && *self.answers() != before {
            return fx.and(self.plan_to_flow(before, cx));
        }
        // What changes the plan after Make the checklist saved it is saved too, as `main` saved
        // the edits that followed; so is a change while that first save waits for its answer,
        // held and sent once the answer comes, so that its edits are not taken as saved with it.
        if self.begun()
            && (self.saved() || waiting)
            && self.stage() == Stage::Checklist
            && *self.answers() != before
        {
            return fx.and(self.plan_fx(cx));
        }
        fx
    }

    fn backups_in(&self, into: &mut faraday_kernel::shared::Backups) {
        self.say_backups(into);
    }

    fn begins(m: &Own) -> bool {
        matches!(
            m,
            Own::Begin { .. } | Own::BeginKey { .. } | Own::Finish { .. }
        )
    }

    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        match n {
            Notice::Shared(Changed::Session(changed)) => match changed {
                session::Changed::KeyCame(_)
                | session::Changed::KeyGone(_)
                | session::Changed::HeldReleased(_) => {
                    // The open item closes when a key goes, as on `main`.
                    if !self.begun() {
                        return FlowFx::<BackUp>::none();
                    }
                    if !matches!(changed, session::Changed::KeyCame(_)) {
                        self.set_open(None);
                        // A file still on the plan is asked for again at Lock and write.
                        self.set_plain_asked(None);
                        self.c32_gone(&cx.view);
                    }
                    if !self.keys_changed(cx) {
                        self.end();
                        return FlowFx::<BackUp>::none().out(Out::Leave(Ending::Left));
                    }
                    FlowFx::<BackUp>::none()
                }
                session::Changed::WalletGone(id) if self.wallet() == Some(*id) => {
                    self.end();
                    FlowFx::<BackUp>::none().out(Out::Leave(Ending::Left))
                }
                // The sheets' and the public files' items are done by what is in the Outbox.
                session::Changed::FileCame(_)
                | session::Changed::FileGone(_)
                | session::Changed::Renamed => {
                    self.files_reread(cx);
                    FlowFx::<BackUp>::none()
                }
                session::Changed::Held(_)
                | session::Changed::HeldByFlow(_)
                | session::Changed::WalletCame(_)
                | session::Changed::WalletGone(_)
                | session::Changed::Network(_) => FlowFx::<BackUp>::none(),
            },
            // A vault opened since Begin may keep the plan for the other key order.
            Notice::Shared(Changed::Vaults(_)) => {
                self.reread_other_order(cx);
                self.vaults_reread(cx);
                FlowFx::<BackUp>::none()
            }
            Notice::Shared(Changed::Settings(_)) => FlowFx::<BackUp>::none(),
            // A stick arriving empties the Krux code item's typed passphrases.
            Notice::Facts(faraday_kernel::FactsChanged::Sticks) if cx.view.facts.stick_in() => {
                self.kef_stick();
                FlowFx::<BackUp>::none()
            }
            Notice::Left => {
                self.left_page();
                FlowFx::<BackUp>::none()
            }
            Notice::Hide | Notice::Facts(_) | Notice::LockStopped => FlowFx::<BackUp>::none(),
        }
    }

    /// The person ended the flow: the codex32 strings typed back or made go.
    fn discard(&mut self) {
        self.forget_typed();
    }

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        match m {
            Own::Begin { wallet, .. } | Own::BeginKey { wallet, .. } | Own::Finish { wallet } => {
                view.session
                    .wallet(*wallet)
                    .is_none()
                    .then_some(Refusal::NoWallet)
            }
            Own::Checklist => self.checklist_refusal(),
            Own::ChangePlan => None,
            Own::Open(item) => self.open_refusal(*item),
            Own::Next(item) => self.next_refusal(*item),
            // New Seed XOR parts are fresh randomness, which Practice does not make (DEMO §4).
            Own::MakeParts { .. } if view.mode.practice => Some(Refusal::Practice),
            Own::MakeParts { seed } => self.parts_refusal(*seed),
            // A press the board takes and does nothing with changes nothing; the lines the lock
            // gives come with the press (`note`), after what a press lets go.
            Own::Board(_)
            | Own::PastLock(_)
            | Own::MarksKept { .. }
            | Own::PlanNow(_)
            | Own::Rename(_)
            | Own::OldDestroyed(_)
            | Own::OldKept(_)
            | Own::NameField(_) => None,
            Own::SetAdd | Own::SetReplace(_) | Own::SetRotate | Own::SetMake => {
                BackUp::c32_refusal(m, view, self.other_order())
            }
            // An answer (the split's result) is never refused (03 section 2.2): `parts_made`
            // drops one that no longer applies and says so.
            Own::PartsMade { .. }
            | Own::FilesListed { .. }
            | Own::StringsMade { .. }
            | Own::OpenString(_)
            | Own::StringKey(_)
            | Own::StringField
            | Own::StringScanned(_)
            | Own::StringNext
            | Own::StringSkip
            | Own::StringList
            | Own::SetMark { .. }
            | Own::SetCounted
            | Own::SetDestroyed(_)
            | Own::SetLeave
            | Own::ShowString(_)
            | Own::ScanCopy
            | Own::SetK(_)
            | Own::SetN(_)
            | Own::SetDrawn { .. }
            | Own::Qr
            | Own::BlockAt(_)
            | Own::Rows(_)
            | Own::Shown
            | Own::Copied { .. }
            | Own::Phrased { .. }
            | Own::PlanSaved(_)
            | Own::VaultSaved(_)
            | Own::LockAnswered(_)
            | Own::StickFilesPut(..)
            | Own::StickPairPut(..)
            | Own::StickFileGone
            | Own::AddPassphrase
            | Own::Dated(_)
            | Own::StringsKept(_)
            | Own::PartChecked { .. }
            | Own::Kef(_)
            | Own::CopyShow
            | Own::CopySeedQr
            | Own::Revealed(_)
            | Own::CodeScanned(_)
            | Own::CopyKey(_)
            | Own::CopyPick(_)
            | Own::CopyAt(_)
            | Own::CopyField
            | Own::CopyPass(_)
            | Own::CopyClear
            | Own::CopyCompact(_)
            | Own::CopyBlock(_)
            | Own::CopyRows(_)
            | Own::CopyScan
            | Own::CopyKeepWords
            | Own::CopyWhich(_)
            | Own::ShowDescriptor => None,
            Own::Keep(_) => self.keeping().is_none().then_some(Refusal::NotListed),
            Own::Plain(_) => self.plain_asked().is_none().then_some(Refusal::NotListed),
            Own::Replace(_) => self.replacing().is_none().then_some(Refusal::NotListed),
            Own::Quick(p) => self.quick_refusal(*p, view),
        }
    }

    fn cancelled(&mut self) -> Ending {
        self.end();
        Ending::Cancelled
    }
}

impl BackUp {
    fn own_step(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        match m {
            // Made the board's by Make a backup plan: the board or the checklist opens again as it
            // was left (`docs/BACKUP-FLOW.md` §19.3).
            Own::Begin { wallet, from } if self.boarded() => self.reopen_or_begin(wallet, from, cx),
            Own::Begin { wallet, from } => self.begin_told(wallet, from, cx),
            Own::BeginKey { wallet, key } => self.begin_key(wallet, key, cx),
            Own::Finish { wallet } => self.reopen_or_begin(wallet, crate::From::Wallet, cx),
            Own::Checklist => match self.make_checklist(cx) {
                Ok(fx) => fx,
                Err(_) => FlowFx::<BackUp>::none(),
            },
            Own::ChangePlan => {
                self.set_stage(Stage::Plan);
                self.set_open(None);
                FlowFx::<BackUp>::none()
            }
            Own::Open(item) => {
                if let Some(n) = self.index_of(item).filter(|&n| self.reachable(n)) {
                    self.set_open(Some(n));
                }
                FlowFx::<BackUp>::none()
            }
            Own::Next(item) => {
                // A refusal leaves the state as it was.
                let _ = self.next(item);
                FlowFx::<BackUp>::none()
            }
            // The split's job comes with the Seed XOR card: the press is only screened here.
            Own::MakeParts { .. } => FlowFx::<BackUp>::none(),
            // A vault found to keep the plan for the other key order refuses from now on.
            Own::PlanSaved(done) => {
                let was = self.sending_ends();
                let fx = match done {
                    Ok(()) => {
                        match was {
                            Some((sent, true)) => self.edits_saved_first(sent),
                            _ => self.edits_saved(),
                        }
                        self.set_saved(true);
                        FlowFx::<BackUp>::none()
                    }
                    // No vault open holds no plan, and says nothing (`main`).
                    Err(faraday_kernel::vaults::PlanRefusal::NoVault) => FlowFx::<BackUp>::none(),
                    // The board's edits stay for the next save.
                    Err(why) => {
                        if matches!(why, faraday_kernel::vaults::PlanRefusal::OtherOrder) {
                            self.set_other_order(true);
                        }
                        FlowFx::<BackUp>::none().note(Refusal::PlanNotSaved(why))
                    }
                };
                if matches!(was, Some((_, true))) {
                    return fx.and(self.plan_fx(cx));
                }
                fx
            }
            Own::VaultSaved(done) => self.vault_saved(done, cx),
            Own::LockAnswered(done) => self.lock_answered(done, cx),
            Own::StickFilesPut(ask, done) => self.stick_files_put(ask, done),
            Own::StickPairPut(ask, done) => self.stick_pair_put(ask, done),
            Own::StickFileGone => FlowFx::<BackUp>::none(),
            Own::Keep(p) => self.keep_press(p, cx),
            Own::Plain(p) => self.plain_press(p, cx),
            Own::Replace(yes) => self.replace_answered(yes, cx),
            // The line stands only for a single key loaded here with no passphrase.
            Own::AddPassphrase => match self.fingerprint_of(0) {
                Some(fp) if self.shape().seeds.len() == 1 => {
                    FlowFx::<BackUp>::none().out(Out::AddPassphrase(fp))
                }
                _ => FlowFx::<BackUp>::none(),
            },
            Own::Board(press) => {
                // A press elsewhere on the board leaves the name as typed.
                self.name_close(true);
                match self.board_pressed(press, cx) {
                    Some(refusal) => FlowFx::<BackUp>::none().note(refusal),
                    None => FlowFx::<BackUp>::none(),
                }
            }
            Own::Rename(p) => {
                let places = self.view().map_or(0, |v| v.places.len());
                if p < places && !self.past_lock() && crate::state::vault_open(&cx.view) {
                    self.name_close(true);
                    self.name_open(p, cx);
                }
                self.board_refresh(cx);
                FlowFx::<BackUp>::none()
            }
            Own::NameField(m) => {
                use faraday_text_field::Last;
                let Some((_, field)) = self.naming_mut() else {
                    return FlowFx::<BackUp>::none();
                };
                let _ = faraday_text_field::update(field, m, cx);
                match field.last() {
                    Last::Enter => {
                        self.name_close(true);
                        self.board_refresh(cx);
                        return self.plan_fx(cx);
                    }
                    Last::Escape => {
                        self.name_close(false);
                        self.board_refresh(cx);
                    }
                    _ => {}
                }
                FlowFx::<BackUp>::none()
            }
            // Back up's paper sections: a kept old part or share destroyed, or still kept.
            Own::OldDestroyed(old) => {
                self.old_destroyed(old, cx);
                FlowFx::<BackUp>::none()
            }
            Own::OldKept(old) => {
                self.old_still_kept(old);
                FlowFx::<BackUp>::none()
            }
            Own::PastLock(past) => {
                if self.begun() {
                    self.set_past_lock(past);
                    self.board_refresh(cx);
                }
                FlowFx::<BackUp>::none()
            }
            // The flow's answer to `Out::Begun`: taken only for the backup begun on that wallet.
            Own::MarksKept { wallet, marks } => {
                self.marks_kept(wallet, &marks, cx);
                FlowFx::<BackUp>::none()
            }
            Own::PlanNow(now) => {
                self.plan_now(*now, cx);
                FlowFx::<BackUp>::none()
            }
            // An answer with no backup begun (one that ended) has nothing to mark.
            Own::Shown
            | Own::ShowDescriptor
            | Own::Copied { .. }
            | Own::Phrased { .. }
            | Own::PartChecked { .. }
                if !self.begun() =>
            {
                FlowFx::<BackUp>::none()
            }
            Own::FilesListed {
                wallet,
                item,
                names,
            } => {
                self.files_listed(wallet, item, names, cx);
                FlowFx::<BackUp>::none()
            }
            Own::Shown => {
                self.marks_mut().shown = true;
                self.remark();
                FlowFx::<BackUp>::none()
            }
            // The wallet's code on its sheet, which the watch-only software reads: the item is
            // done once it is shown (`main`'s `QrWallet`).
            Own::ShowDescriptor => {
                let Some(wallet) = self.wallet().and_then(|id| cx.view.session.wallet(id)) else {
                    return FlowFx::<BackUp>::none();
                };
                let text = wallet.policy.to_descriptor_checksummed();
                let code = Out::Code(faraday_kernel::CodeOf::Descriptor(wallet.id), text);
                self.marks_mut().shown = true;
                self.remark();
                FlowFx::<BackUp>::none().out(code)
            }
            // Every form of the seed's copy matched: its words typed back and its SeedQR scanned.
            Own::Copied { seed } => {
                let marks = self.marks_mut();
                if !marks.typed.contains(&seed) {
                    marks.typed.push(seed);
                }
                if !marks.scanned.contains(&seed) {
                    marks.scanned.push(seed);
                }
                self.remark();
                FlowFx::<BackUp>::none()
            }
            Own::Phrased { seed } => {
                let marks = self.marks_mut();
                if !marks.phrased.contains(&seed) {
                    marks.phrased.push(seed);
                }
                self.remark();
                FlowFx::<BackUp>::none()
            }
            Own::PartChecked { seed, part } => {
                let marks = self.marks_mut();
                if !marks.parts.contains(&(seed, part)) {
                    marks.parts.push((seed, part));
                }
                self.remark();
                FlowFx::<BackUp>::none()
            }
            Own::PartsMade { seed, parts } => self.parts_made(seed, parts, cx),
            Own::StringsMade { seed, strings } => {
                self.c32_made(seed, strings);
                self.strings_kept(seed)
            }
            Own::OpenString(j) => {
                self.c32_open(j);
                FlowFx::<BackUp>::none()
            }
            Own::StringKey(key) => {
                self.c32_key(key, cx);
                FlowFx::<BackUp>::none()
            }
            // The field is focused by being drawn so; the press has nothing more to do.
            Own::StringField => FlowFx::<BackUp>::none(),
            // The scan's text comes back by one message: the open Krux code item's drawn copy,
            // or a codex32 string.
            Own::StringScanned(text) if self.open_kef().is_some() => {
                self.kef_own(crate::KefMsg::Scanned(text), cx)
            }
            Own::StringScanned(text) if self.open_copy().is_some() => {
                self.copy_scanned(text.as_str().as_bytes(), cx);
                FlowFx::<BackUp>::none()
            }
            // A code that is no text: a Compact SeedQR's entropy for the open copy item, or a
            // Krux code read as its raw bytes for the open Krux code item.
            Own::CodeScanned(code) => {
                if self.open_kef().is_some() {
                    self.kef_scanned(code.expose(), !cx.view.facts.cameras.is_empty());
                } else if self.open_copy().is_some() {
                    self.copy_scanned(code.expose(), cx);
                }
                FlowFx::<BackUp>::none()
            }
            Own::StringScanned(text) => {
                self.c32_scanned(&text, cx);
                FlowFx::<BackUp>::none()
            }
            Own::StringNext => self.c32_next(cx),
            Own::StringSkip => self.c32_skip(cx),
            Own::StringList => {
                self.c32_list();
                FlowFx::<BackUp>::none()
            }
            Own::SetAdd => self.set_action(SetAction::Add, cx),
            Own::SetReplace(j) => self.set_action(SetAction::Replace(j), cx),
            Own::SetRotate => self.set_action(SetAction::Rotate, cx),
            Own::SetMark { j, mark } => self.set_action(SetAction::Mark(j, mark), cx),
            Own::SetCounted => self.set_action(SetAction::Counted, cx),
            Own::SetDestroyed(j) => self.set_action(SetAction::Destroyed(j), cx),
            Own::SetLeave => self.set_action(SetAction::Leave, cx),
            // The string shows only once the device check has answered the press's own ask; a
            // press while it shows hides it.
            Own::ShowString(j) => match self.c32_show(j) {
                Some(gate) => FlowFx::<BackUp>::none().out(Out::Reveal(gate)),
                None => FlowFx::<BackUp>::none(),
            },
            // The device check's answer to a reveal part's own ask: the copy item's seed,
            // passphrase or SeedQR, or the codex32 item's string, opens only on it.
            Own::Revealed(answer) => {
                self.c32_revealed(answer);
                let open = self.open_copy();
                let place = open.and_then(|of| self.copy_place(of, &cx.view));
                let seedqr = open.is_some_and(|of| self.copy_seedqr(of, &cx.view));
                self.copy_mut().revealed(answer, open, place, seedqr, cx);
                FlowFx::<BackUp>::none()
            }
            // The seed, passphrase or SeedQR shows only once the device check has answered the
            // press's own ask.
            Own::CopyShow => self.copy_show(self.open_copy().map(crate::copy::Shows::Text)),
            Own::CopySeedQr => self.copy_show(match self.open_copy() {
                Some(crate::copy::Of::Words(i))
                    if self.copy_seedqr(crate::copy::Of::Words(i), &cx.view) =>
                {
                    Some(crate::copy::Shows::SeedQr(i))
                }
                _ => None,
            }),
            Own::CopyKey(key) => {
                self.copy_key(key, cx);
                FlowFx::<BackUp>::none()
            }
            Own::CopyPick(n) => {
                self.copy_grid(faraday_word_grid::Msg::Pick(n), cx);
                FlowFx::<BackUp>::none()
            }
            Own::CopyAt(to) => {
                self.copy_grid(faraday_word_grid::Msg::Place(to), cx);
                FlowFx::<BackUp>::none()
            }
            // The grid is focused by its own caret; the press has nothing more to do.
            Own::CopyField => FlowFx::<BackUp>::none(),
            Own::CopyPass(press) => {
                if let Some(of) = self.open_copy()
                    && let Some(check) = self.copy_mut().check_mut(of)
                {
                    check.pass_press(press, cx);
                }
                FlowFx::<BackUp>::none()
            }
            Own::CopyClear => {
                self.copy_mut().clear();
                FlowFx::<BackUp>::none()
            }
            Own::CopyCompact(compact) => {
                let place = self
                    .open_copy()
                    .and_then(|of| self.copy_place(of, &cx.view));
                self.copy_mut().set_compact(compact, place, cx);
                FlowFx::<BackUp>::none()
            }
            Own::CopyBlock(b) => {
                self.copy_mut().mark(b);
                FlowFx::<BackUp>::none()
            }
            Own::CopyRows(r) => {
                self.copy_mut().mark_rows(r);
                FlowFx::<BackUp>::none()
            }
            // Only a seed copied as a SeedQR has a drawn copy to scan.
            Own::CopyScan => {
                if self.copy_scan_offered(&cx.view) {
                    FlowFx::<BackUp>::none().out(Out::Scan(ScanFor::CheckCopy))
                } else {
                    FlowFx::<BackUp>::none()
                }
            }
            Own::CopyKeepWords => {
                self.copy_keep_words(cx);
                FlowFx::<BackUp>::none()
            }
            Own::CopyWhich(p) => {
                self.copy_which(p);
                FlowFx::<BackUp>::none()
            }
            // No vault open keeps the plan: the date is not kept, and nothing is said (`main`).
            Own::Dated(Ok(()) | Err(faraday_kernel::vaults::PlanRefusal::NoVault)) => {
                FlowFx::<BackUp>::none()
            }
            Own::StringsKept(kept) => self.strings_answered(kept, cx),
            Own::Dated(Err(why)) => FlowFx::<BackUp>::none().note(Refusal::PlanNotSaved(why)),
            Own::SetK(d) => self.set_action(SetAction::K(d), cx),
            Own::SetN(d) => self.set_action(SetAction::N(d), cx),
            Own::SetMake => self.c32_make(cx),
            Own::SetDrawn { ticket, got } => self.c32_drawn(ticket, got, cx),
            Own::Qr => {
                self.c32_qr(cx);
                FlowFx::<BackUp>::none()
            }
            Own::BlockAt(b) => {
                self.c32_mark(b);
                FlowFx::<BackUp>::none()
            }
            Own::Rows(r) => {
                self.c32_mark_rows(r);
                FlowFx::<BackUp>::none()
            }
            Own::Kef(m) => self.kef_own(m, cx),
            Own::Quick(p) => self.quick_press(p, cx),
            // Only a string made here has a drawn copy to scan.
            Own::ScanCopy => {
                if self.c32_can_scan() {
                    FlowFx::<BackUp>::none().out(Out::Scan(ScanFor::Text))
                } else {
                    FlowFx::<BackUp>::none()
                }
            }
        }
    }

    /// Show (or Hide) `k` of the open copy item: an ask of the device check, or nothing.
    fn copy_show(&mut self, k: Option<crate::copy::Shows>) -> FlowFx<BackUp> {
        match k.and_then(|k| self.copy_mut().press_show(k)) {
            Some(gate) => FlowFx::<BackUp>::none().out(Out::Reveal(gate)),
            None => FlowFx::<BackUp>::none(),
        }
    }

    fn set_action(&mut self, action: SetAction, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        self.c32_set(action, cx);
        FlowFx::<BackUp>::none()
    }

    /// Why the plan is not made into the checklist: a key kept nowhere or a vault with no seed.
    pub(crate) fn checklist_refusal(&self) -> Option<Refusal> {
        // A checklist of no backup (none begun, or one ended) is refused.
        let Some(mapped) = self.mapped() else {
            return Some(Refusal::NoWallet);
        };
        // A backup past its lock keeps its plan until its writes are done (`docs/BACKUP-FLOW.md`
        // §15.8), whatever the board was changed to.
        if self.past_lock() {
            return Some(Refusal::PastLock);
        }
        // A vault keeps the plan for the other key order: the plan made now would be lost.
        if self.other_order() {
            return Some(Refusal::OtherKeyOrder);
        }
        if let Some(why) = self.file_not_written() {
            return Some(why);
        }
        if let Some(why) = self.kept_nowhere() {
            return Some(why);
        }
        if self.answers().empty_vault().is_some() {
            return Some(Refusal::EmptyVault);
        }
        // A wallet of several keys whose description is kept nowhere cannot be put back together.
        if self.shape().multi()
            && !faraday_plan::description_kept_on(self.shape(), self.answers(), mapped)
        {
            return Some(Refusal::KeptNowhere(crate::board::lines::description_line(
                self.shape(),
                mapped,
            )));
        }
        None
    }

    /// A seed the plan keeps nowhere, or whose passphrase it keeps nowhere, of every key that was
    /// here in this backup: asked at Make the checklist, and again wherever the backup is locked to
    /// be written or ends, as a key may come or go once the checklist is made.
    pub(crate) fn kept_nowhere(&self) -> Option<Refusal> {
        let seeds: Vec<usize> = (0..self.kept_shape().seeds.len()).collect();
        faraday_plan::kept_nowhere_on(self.kept_shape(), self.kept_mapped()?, &seeds)
            .map(Refusal::KeptNowhere)
    }

    /// Why a checklist with every item done is no backup; `None` while an item is left.
    fn end_refusal(&self) -> Option<Refusal> {
        let done = !self.rows().is_empty() && self.waiting().is_none();
        done.then(|| self.kept_nowhere()).flatten()
    }

    fn make_checklist(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<BackUp>, Refusal> {
        if let Some(refusal) = self.checklist_refusal() {
            return Err(refusal);
        }
        self.set_stage(Stage::Checklist);
        Ok(self.plan_fx(cx))
    }

    /// The plan put in the open vaults, as Make the checklist keeps it (`main`'s `plan_save`): the
    /// vault owner writes it where a vault keeps it, else into the current one. Nothing where the
    /// wallet is gone. This backup is begun outside a wallet's flow, which has no vaults of its
    /// own to write or to leave out, so nothing is deleted. Nothing either for a backup past its
    /// lock, whose plan is the wallet's flow's.
    pub(crate) fn plan_fx(&mut self, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        use faraday_kernel::vaults::{Plan, PlanChange};
        if self.past_lock() {
            return FlowFx::<BackUp>::none();
        }
        let Some(wallet) = self.wallet().and_then(|id| cx.view.session.wallet(id)) else {
            return FlowFx::<BackUp>::none();
        };
        // A save waits for its answer: a second goes after it, with what came since.
        if !self.sending_begins() {
            return FlowFx::<BackUp>::none();
        }
        let change = PlanChange::Save(Box::new(self.plan_save(wallet, cx)));
        FlowFx::<BackUp>::none().change(Plan(Box::new(change)), false, |_, done| {
            faraday_kernel::FlowMsg::Own(Own::PlanSaved(done))
        })
    }

    /// The plan as the vault owner saves it, with the places' names as typed.
    pub(crate) fn plan_save(
        &self,
        wallet: &faraday_kernel::session::WalletView,
        cx: &Ctx<'_>,
    ) -> faraday_kernel::vaults::PlanSave {
        faraday_kernel::vaults::PlanSave {
            wallet_text: String::from(&*wallet.policy.to_descriptor_checksummed()), // public text: a place's name and the plan's public text
            policy: wallet.policy.clone(),
            held: Vec::new(),
            shape: self.shape().clone(),
            medium: String::from(crate::plan::medium_cap(cx.view.facts.medium)), // public text: a place's name and the plan's public text
            answers: self.answers().clone(),
            names: self.names().to_vec(),
            notes: None,
            edits: self.edits().to_vec(),
            replaced: self.replaced().to_vec(),
            flow: Vec::new(),
            left_out: Vec::new(),
        }
    }

    /// The copy just matched, known by its place, dated in the notes of the plan each open vault
    /// keeps for the wallet (`main`'s `dated_add`): what the Backups list reads as when that copy
    /// was last checked. Today is the person's local day, empty while the clock is not checked
    /// (the backups list's dating). A vault that keeps no plan for the wallet takes no note.
    pub(crate) fn dating_fx(&mut self, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        use faraday_kernel::vaults::{NoteEdit, Plan, PlanChange, PlanNotes};
        let Some((p, what)) = self.copy_mut().take_dated() else {
            return FlowFx::<BackUp>::none();
        };
        let Some(wallet) = self.wallet().and_then(|id| cx.view.session.wallet(id)) else {
            return FlowFx::<BackUp>::none();
        };
        let change = PlanChange::Notes(Box::new(PlanNotes {
            policy: wallet.policy.clone(),
            edit: NoteEdit::Check {
                things: vec![(faraday_plan::At::Place(p), what)],
                date: crate::copy::today(&cx.view.clock, cx.view.settings.zone_min),
            },
            plan: None,
        }));
        FlowFx::<BackUp>::none().change(Plan(Box::new(change)), false, |_, done| {
            faraday_kernel::FlowMsg::Own(Own::Dated(done))
        })
    }

    /// Why the row of `item` does not open: it is not on the checklist, or an item before it is
    /// not done.
    pub(crate) fn open_refusal(&self, item: Item) -> Option<Refusal> {
        let Some(n) = self.index_of(item) else {
            return Some(Refusal::NotListed);
        };
        if self.reachable(n) {
            return None;
        }
        let first = self.waiting()?;
        Some(Refusal::Waits(self.rows()[first].title.clone()))
    }

    /// Why `item` is not left for the next: an item needs to be done first, but the templates
    /// and the envelopes are settled by the step itself. An item not on the checklist is refused.
    pub(crate) fn next_refusal(&self, item: Item) -> Option<Refusal> {
        let Some(n) = self.index_of(item) else {
            return Some(Refusal::NotListed);
        };
        // An item that now waits for another (a key came and added an undone one before it) is
        // not left from a frame drawn earlier.
        if !self.reachable(n) {
            return self.open_refusal(item);
        }
        let row = self.rows().get(n)?;
        let settled = matches!(item, Item::Templates | Item::Envelopes);
        (!row.done && !settled).then_some(Refusal::NotDone)
    }

    /// Leaves the row of `item`: the templates and the envelopes are done by this press, and the
    /// next item not done opens; any other item is done already and the one after it opens.
    fn next(&mut self, item: Item) -> Result<(), Refusal> {
        if let Some(refusal) = self.next_refusal(item) {
            return Err(refusal);
        }
        let Some(n) = self.index_of(item) else {
            return Err(Refusal::NotListed);
        };
        match item {
            Item::Templates => self.marks_mut().printed = true,
            Item::Envelopes => self.marks_mut().envelopes = true,
            _ => {}
        }
        self.remark();
        let after = if matches!(item, Item::Templates | Item::Envelopes) {
            self.waiting()
        } else {
            Some(n + 1).filter(|&k| k < self.rows().len())
        };
        self.set_open(after.filter(|&k| self.reachable(k)));
        Ok(())
    }

    /// Why seed `seed` is not split again (`main`'s rule): its key already has a set, and the
    /// plan, read at Begin, cannot keep that set as one more old set (four a seed). A key with no
    /// set takes its first; a set whose parts the plan does not place leaves nothing to keep.
    fn parts_refusal(&self, seed: usize) -> Option<Refusal> {
        if self.parts_of(seed) == 0 {
            return None;
        }
        let mut trial = self.answers().clone();
        let room = trial
            .xor(seed)
            .cloned()
            .and_then(|cur| trial.make_new_parts(self.shape(), seed, cur));
        room.is_none().then_some(Refusal::NoMoreOldParts)
    }

    /// Seed `seed` was split into `parts`: the first set of a key joins the plan. An answer that
    /// no longer applies (the key has a set by now) is dropped, and the person is told.
    fn parts_made(&mut self, seed: usize, parts: Vec<[u8; 4]>, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        if self.wallet().is_none() {
            // The backup ended while the parts were being made: nothing to join them to.
            return FlowFx::<BackUp>::none();
        }
        if self.parts_refusal(seed).is_some() {
            return FlowFx::<BackUp>::none().note(Refusal::NoMoreOldParts);
        }
        let new = Xor { seed, parts };
        let mut answers: Answers = self.answers().clone();
        let mut replaced = None;
        if self.parts_of(seed) > 0 {
            // Make new parts: the old set's placed parts stay as kept old parts.
            replaced = answers.xor(seed).cloned();
            if answers
                .make_new_parts(self.shape(), seed, new.clone())
                .is_none()
            {
                return FlowFx::<BackUp>::none().note(Refusal::NoMoreOldParts);
            }
        }
        // A note on a part of the set replaced follows the part to its kept old place when the
        // plan is saved.
        if let Some(old) = replaced {
            self.note_replaced(seed, old);
        }
        let (mut xor, slip39) = self.set_facts(&cx.view);
        if let Some(slot) = xor.get_mut(seed) {
            *slot = Some(faraday_vault::xor::XorFacts {
                parts: new.parts.clone(),
            });
        }
        sets::sync_placed(&mut answers, self.shape(), &xor, &slip39);
        // The seed's checked parts were of the set before, and its old parts' answers too.
        self.marks_mut().parts.retain(|&(s, _)| s != seed);
        self.old_answered_mut()
            .retain(|o| !matches!(o, crate::Old::Part(s, _) if *s == seed));
        self.set_part_count(seed, new.parts.len());
        self.set_answers(answers, cx);
        FlowFx::<BackUp>::none()
    }
}
