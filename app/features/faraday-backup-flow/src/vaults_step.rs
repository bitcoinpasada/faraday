//! The Vaults card's presses (`docs/BACKUP-FLOW.md` §4.3): each existing vault of the plan is
//! tried with a vault file of the inbox or the outbox, opened, and unlocked by the vault owner
//! with the passphrase typed (`vaults::FlowUnlock`); the step goes on once every vault the plan
//! round needs is open. A new vault of the plan is made with Make a new vault
//! (`vaults::FlowCreate`), and a vault unlocked anywhere is open for the flow too.

use faraday_kernel::feature::{UnlockAnswer, UnlockWhy};
use faraday_kernel::session::FileKind;
use faraday_kernel::vaults::{FlowCreate, FlowCreated, FlowUnlock};
use faraday_kernel::{Ctx, FileId, FlowFx, FlowMsg, View};
use faraday_keys::vault::VaultId;
use faraday_pass_field as pass;
use faraday_port::event::Typed;
use faraday_strings::EN;
use faraday_text::Text;

use crate::plan::VaultPlan;
use crate::wallet::{gives, secret, shows};
use crate::{BackupFlow, Own, Step};

/// The vault files of the inbox and the outbox, by handle and name: what a vault of the plan can
/// be tried with.
pub(crate) fn vault_files(view: &View<'_>) -> Vec<(FileId, Text)> {
    view.session
        .inbox()
        .iter()
        .chain(view.session.outbox())
        .filter(|f| f.kind == FileKind::Vault)
        .map(|f| (f.id, f.name.clone()))
        .collect()
}

impl BackupFlow {
    /// The file vault `v` is opened from: its file once proved, else the one tried for it.
    pub(crate) fn vault_file(&self, v: usize) -> Option<&Text> {
        let vp = self.plan.vaults.get(v)?;
        vp.file.as_ref().or(vp.trying.as_ref())
    }

    /// The vault owner's handle of vault `v`, while it is open: found by the identifier the plan
    /// knows it by (`main`'s `flow_open_index`), so a vault taken out of the plan is never found
    /// for the one that took its number.
    pub(crate) fn open_id(&self, v: usize) -> Option<VaultId> {
        let salt = self.plan.vaults.get(v)?.salt?;
        self.live
            .opened
            .iter()
            .find(|(s, _)| *s == salt)
            .map(|(_, id)| *id)
    }

    /// Vault `v` is open, as the vault owner answered its unlock.
    pub(crate) fn vault_open(&self, v: usize) -> bool {
        self.open_id(v).is_some()
    }

    /// Every vault the next step needs is open: the Vaults card goes on.
    pub(crate) fn vaults_open(&self) -> bool {
        self.needed_vaults().iter().all(|&v| self.vault_open(v))
    }

    /// The vaults that must be open for the key to be
    /// made or copied (`main`'s `flow_needed_vaults`): every one the plan uses; in the round, those
    /// added and, of those the key is in, one that holds it. For a wallet, those that hold what the
    /// added ones take: `main` counts the seeds, and here everything the plan puts in a vault does.
    pub(crate) fn needed_vaults(&self) -> Vec<usize> {
        let used = self.plan.used_vaults();
        if !self.adding {
            return used;
        }
        let (holders, mut need): (Vec<usize>, Vec<usize>) =
            used.into_iter().partition(|v| self.made_in.contains(v));
        let open_first = || {
            let (open, shut): (Vec<usize>, Vec<usize>) =
                holders.iter().partition(|&&v| self.vault_open(v));
            open.into_iter().chain(shut)
        };
        let Some(part) = self.wallet.as_ref() else {
            need.extend(open_first().next());
            return need;
        };
        let mut want: Vec<usize> = part
            .takes
            .iter()
            .filter(|(v, _)| need.contains(v))
            .flat_map(|(_, marks)| marks.iter().copied())
            .collect();
        // What a vault of the round gives up leaves it only where it is seen held elsewhere: the
        // vault that has it is asked for too, where none of the round takes it.
        let round = part.sealed.iter().filter(|(v, _)| need.contains(v));
        let mut gone: Vec<usize> = round
            .flat_map(|(_, marks)| marks.iter().copied())
            .filter(|&mark| secret(mark) && !want.iter().any(|&w| shows(&[w], mark)))
            .collect();
        for v in open_first() {
            let had = part.sealed.iter().find(|(u, _)| *u == v);
            let had = had.map_or(&[][..], |(_, marks)| marks.as_slice());
            let before = want.len() + gone.len();
            want.retain(|&mark| !gives(had, mark));
            gone.retain(|&mark| !shows(had, mark));
            if want.len() + gone.len() < before {
                need.push(v);
            }
        }
        need
    }

    /// **Make {vault}**: Make a new vault opens under the plan's name for vault `v`, which is not
    /// made yet. One is made at a time, and none while an unlock runs.
    pub(crate) fn create_vault(&mut self, v: usize) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        if !self.can_create(v) {
            return none;
        }
        self.live.creating = Some(v);
        let name = Text::fill(EN.backup_flow_vault_n, &[&Text::num(v as u64 + 1)]);
        none.change(FlowCreate { name }, v, |v, made| {
            FlowMsg::Own(Own::VaultMade(v, made))
        })
    }

    /// The vault **Make {vault}** is pressed for by itself once the last stick is bound (`main`'s
    /// `flow_create_first`): the first new one, where making is all there is to do, with no vault
    /// open and none of those still needed there to be opened. Main also leaves a set-up that only
    /// brings in existing vaults alone: here such a plan's vaults are existing ones.
    pub(crate) fn first_to_make(&self, view: &View<'_>) -> Option<usize> {
        if !view.vaults.open_names().is_empty() || self.live.creating.is_some() {
            return None;
        }
        let mut left = self.needed_vaults();
        left.retain(|&v| !self.vault_open(v));
        let all_new = left.iter().all(|&v| self.can_create(v));
        left.into_iter().min().filter(|_| all_new)
    }

    /// Whether vault `v` is one of the plan's to make now.
    pub(crate) fn can_create(&self, v: usize) -> bool {
        self.step == Step::Vaults
            && self.live.unlocking.is_none()
            && self.plan.used_vaults().contains(&v)
            && self
                .plan
                .vaults
                .get(v)
                .is_some_and(|vp| !vp.existing && !vp.found())
    }

    /// The vault owner's answer to vault `v`'s **Make {vault}**: the plan knows the vault made by
    /// its file and identifier from now, and it is open once unlocked (`vault_opened`).
    pub(crate) fn vault_made(&mut self, v: usize, made: Option<FlowCreated>) {
        if self.live.creating != Some(v) {
            return;
        }
        self.live.creating = None;
        let (Some(made), Some(vp)) = (made, self.plan.vaults.get_mut(v)) else {
            return;
        };
        if !vp.existing && !vp.found() {
            vp.file = Some(made.file);
            vp.salt = Some(made.id);
        }
    }

    /// Open vault `id` was unlocked, here or on another page: it is open for the flow whose plan
    /// has it.
    pub(crate) fn vault_opened(&mut self, id: VaultId, view: &View<'_>) {
        let Some(salt) = view.vaults.open().vault_id(id) else {
            return;
        };
        let Some(v) = (0..self.plan.vaults.len()).find(|&v| self.plan.vaults[v].salt == Some(salt))
        else {
            return;
        };
        self.live.opened.retain(|(s, _)| *s != salt);
        self.live.opened.push((salt, id));
        // Its own unlock under way answers for itself (`unlocked`).
        if self.live.opening == Some(v) && self.live.unlocking.is_none() {
            self.live.opening = None;
            self.live.pass = None;
            self.live.vault_why = None;
        }
    }

    /// **Use {file} for {vault}**: vault `v` is tried with that vault file of the inbox or the
    /// outbox, and its passphrase field opens. Only an existing vault not yet open is tried, and
    /// none while an unlock runs.
    pub(crate) fn use_file(&mut self, v: usize, file: FileId, view: &View<'_>) {
        if self.step != Step::Vaults || self.vault_open(v) || self.live.unlocking.is_some() {
            return;
        }
        let Some((_, name)) = vault_files(view).into_iter().find(|(id, _)| *id == file) else {
            return;
        };
        let Some(vp) = self.plan.vaults.get_mut(v).filter(|vp| vp.existing) else {
            return;
        };
        vp.trying = Some(name);
        self.live.no_pass = None;
        self.open_vault(v);
    }

    /// **Open {vault}**: vault `v`'s passphrase field opens, empty; another vault's closes, with
    /// what was typed in it.
    pub(crate) fn open_vault(&mut self, v: usize) {
        if self.step != Step::Vaults
            || self.vault_open(v)
            || self.vault_file(v).is_none()
            || self.live.unlocking.is_some()
        {
            return;
        }
        self.live.opening = Some(v);
        self.live.pass = Some(pass::State::new(pass::Kind::Vault, pass::Where::Unlock));
        self.live.vault_why = None;
        self.live.not_it = None;
    }

    /// A press on the open passphrase field.
    pub(crate) fn pass_press(&mut self, p: pass::Press, cx: &Ctx<'_>) {
        if let Some(st) = self.live.pass.as_mut() {
            let _ = pass::update(st, pass::Msg::Press(p), cx);
        }
    }

    /// A key typed into the open passphrase field, by its route: Enter unlocks.
    pub(crate) fn pass_key(&mut self, typed: Typed, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        if self.shown() != Step::Vaults || self.live.unlocking.is_some() {
            return none;
        }
        let (Some(v), Some(st)) = (self.live.opening, self.live.pass.as_mut()) else {
            return none;
        };
        let _ = pass::update(st, pass::Msg::Key(typed.key, typed.by.into()), cx);
        match st.last() {
            pass::Last::Enter => self.unlock(v, cx),
            pass::Last::Refused(_)
            | pass::Last::Nothing
            | pass::Last::Typed
            | pass::Last::Moved
            | pass::Last::Escape
            | pass::Last::Ignored => none,
        }
    }

    /// **Unlock {vault}**: the vault owner unlocks vault `v`'s file with the passphrase typed,
    /// which leaves the field. One unlock is out at a time.
    pub(crate) fn unlock(&mut self, v: usize, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        if self.step != Step::Vaults
            || self.live.opening != Some(v)
            || self.live.unlocking.is_some()
            || self.vault_open(v)
        {
            return none;
        }
        let Some(name) = self.vault_file(v).cloned() else {
            return none;
        };
        let Some(file) = vault_files(&cx.view)
            .into_iter()
            .find(|(_, n)| *n == name)
            .map(|(id, _)| id)
        else {
            self.live.vault_why = Some((v, UnlockAnswer::Refused(UnlockWhy::VaultGone)));
            return none;
        };
        let Some(passphrase) = self
            .live
            .pass
            .as_mut()
            .filter(|st| !st.is_empty())
            .map(pass::State::take)
        else {
            self.live.vault_why = Some((v, UnlockAnswer::Refused(UnlockWhy::TypeThePassphrase)));
            return none;
        };
        self.live.unlocking = Some(v);
        self.live.vault_why = None;
        none.change(
            FlowUnlock {
                file,
                name,
                passphrase,
                known: self.plan.vaults.get(v).and_then(|vp| vp.salt),
                others: self.other_salts(v),
            },
            v,
            |v, done| FlowMsg::Own(Own::Unlocked(v, done)),
        )
    }

    /// **I do not have its passphrase**: vault `v`'s passphrase field closes. A vault the plan knows
    /// goes back to its own copy where another file was tried; any other keeps its file and is
    /// offered **A new vault beside it** and **Use another stick**, put away by a second press
    /// (`main`'s `F::NoPass`).
    pub(crate) fn no_passphrase(&mut self, v: usize) {
        if self.step != Step::Vaults || self.vault_open(v) || self.live.unlocking.is_some() {
            return;
        }
        let Some(vp) = self.plan.vaults.get_mut(v) else {
            return;
        };
        let given_up = vp.salt.is_some() && vp.trying.take().is_some();
        self.live.no_pass = (!given_up && self.live.no_pass != Some(v)).then_some(v);
        if self.live.opening == Some(v) {
            self.live.opening = None;
            self.live.pass = None;
        }
        self.live.vault_why = None;
    }

    /// Whether vault `v`'s row offers what is left without its passphrase. In the round after the lock
    /// it does not: the plan would forget a vault that is sealed and on its sticks. The vault the round
    /// adds comes off the plan again on the board.
    pub(crate) fn without_passphrase(&self, v: usize) -> bool {
        self.live.no_pass == Some(v)
            && !self.adding
            && self.step == Step::Vaults
            && !self.vault_open(v)
            && self.live.unlocking.is_none()
    }

    /// **A new vault beside it**, where the row offers it: vault `v` of the plan becomes a new one,
    /// written beside the file on the stick, which stays as it is, in Files too.
    pub(crate) fn new_beside(&mut self, v: usize) {
        if self.without_passphrase(v) {
            self.beside_it(v);
            self.live.not_it = None;
        }
    }

    /// **Use another stick**, where the row offers it: back to Bring in the sticks for vault `v`'s
    /// places, the vault an existing one with no file chosen.
    pub(crate) fn another_stick(&mut self, v: usize) {
        if !self.without_passphrase(v) {
            return;
        }
        let Some(vp) = self.plan.vaults.get_mut(v) else {
            return;
        };
        *vp = VaultPlan {
            existing: true,
            ..VaultPlan::default()
        };
        for s in &mut self.slots {
            let place = s.target.place().and_then(|p| self.plan.places.get(p));
            if place.is_some_and(|vs| vs.contains(&v)) {
                s.bound = None;
            }
        }
        self.step = Step::Sticks;
        self.live.enter();
        self.live.open = Some(Step::Sticks);
    }

    /// The identifiers of the plan's vaults but `v`.
    fn other_salts(&self, v: usize) -> Vec<[u8; 32]> {
        let vaults = self.plan.vaults.iter().enumerate();
        vaults
            .filter(|(w, _)| *w != v)
            .filter_map(|(_, vp)| vp.salt)
            .collect()
    }

    /// The file tried for vault `v` is another vault, and the row says so. A vault the plan knows
    /// goes back to its own copy; any other keeps the file, with the ways on that need no
    /// passphrase of it (`main`'s `flow_bind_ids`).
    fn not_this_vault(&mut self, v: usize) {
        let file = self.vault_file(v).cloned().unwrap_or_default();
        let Some(vp) = self.plan.vaults.get_mut(v) else {
            return;
        };
        if vp.salt.is_some() {
            vp.trying = None;
        } else {
            self.live.no_pass = Some(v);
        }
        self.live.opening = None;
        self.live.pass = None;
        self.live.not_it = Some((v, file));
    }

    /// **Keep locked**, at **Open this copy?** over the card: the passphrase field closes. A vault
    /// the plan knows goes back to its own copy; any other keeps its file. The row offers **Open**
    /// again (`main`'s `flow_unlock_given_up`).
    fn kept_locked(&mut self, v: usize) {
        if let Some(vp) = self.plan.vaults.get_mut(v).filter(|vp| vp.salt.is_some()) {
            vp.trying = None;
        }
        if self.live.no_pass == Some(v) {
            self.live.no_pass = None;
        }
        self.live.opening = None;
        self.live.pass = None;
        self.live.vault_why = None;
    }

    /// The vault owner's answer to vault `v`'s unlock. An open vault that is another vault of
    /// the plan, or whose identifier differs from the one the plan knows, is not taken: "{file}
    /// is not {vault}". Otherwise the plan knows the vault by its file and identifier from now.
    pub(crate) fn unlocked(
        &mut self,
        v: usize,
        answer: Result<VaultId, UnlockAnswer>,
        view: &View<'_>,
    ) {
        if self.live.unlocking != Some(v) {
            return;
        }
        self.live.unlocking = None;
        let id = match answer {
            Ok(id) => id,
            // Another unlock took its place, or the try ended with nothing to say.
            Err(UnlockAnswer::Ended) => return,
            // The vault owner has closed it again.
            Err(UnlockAnswer::Another) => return self.not_this_vault(v),
            Err(UnlockAnswer::KeptLocked) => return self.kept_locked(v),
            Err(why) => {
                self.live.vault_why = Some((v, why));
                return;
            }
        };
        // Closed again since: there is nothing open to take.
        let Some(identifier) = view.vaults.open().vault_id(id) else {
            return;
        };
        let known = self.plan.vaults.get(v).and_then(|vp| vp.salt);
        let differs = known.is_some_and(|k| k != identifier);
        // Another vault that was open before this unlock: it stays open.
        if differs || self.other_salts(v).contains(&identifier) {
            return self.not_this_vault(v);
        }
        let file = self.vault_file(v).cloned().unwrap_or_default();
        if let Some(vp) = self.plan.vaults.get_mut(v) {
            vp.file = Some(file);
            vp.trying = None;
            vp.salt = Some(identifier);
        }
        self.live.opened.retain(|(s, _)| *s != identifier);
        self.live.opened.push((identifier, id));
        self.live.opening = None;
        self.live.pass = None;
        self.live.vault_why = None;
        self.live.not_it = None;
        self.live.no_pass = None;
    }

    /// A vault the vault owner closed is not open for the flow any more.
    pub(crate) fn vault_closed(&mut self, id: VaultId) {
        self.live.opened.retain(|(_, o)| *o != id);
    }
}
