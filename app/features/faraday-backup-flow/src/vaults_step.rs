//! The Vaults card's presses (`docs/BACKUP-FLOW.md` §4.3): each existing vault of the plan is
//! tried with a vault file of the inbox or the outbox, opened, and unlocked by the vault owner
//! with the passphrase typed (`vaults::FlowUnlock`); the step goes on once every vault the plan
//! uses is open.

use faraday_kernel::feature::{UnlockAnswer, UnlockWhy};
use faraday_kernel::session::FileKind;
use faraday_kernel::vaults::{FlowCreate, FlowMade, FlowUnlock};
use faraday_kernel::{Ctx, FileId, FlowFx, FlowMsg, View};
use faraday_keys::vault::VaultId;
use faraday_pass_field as pass;
use faraday_port::event::Typed;
use faraday_text::Text;

use crate::plan::VaultPlan;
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

    /// Every vault the plan uses is open: the Vaults card goes on.
    pub(crate) fn vaults_open(&self) -> bool {
        self.plan.used_vaults().iter().all(|&v| self.vault_open(v))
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

    /// Whether a press of the Vaults card acts on vault `v`: at the step, the vault not open, and
    /// neither an unlock nor Make a new vault under way.
    fn vault_free(&self, v: usize) -> bool {
        self.step == Step::Vaults
            && !self.vault_open(v)
            && self.live.unlocking.is_none()
            && self.live.creating.is_none()
    }

    /// **I do not have its passphrase**: the file tried for vault `v` is given up. A vault the plan
    /// knows goes back to its own copy; any other is offered **A new vault beside it** and **Use
    /// another stick**, put away by a second press (`main`'s `F::NoPass`).
    pub(crate) fn no_passphrase(&mut self, v: usize) {
        if !self.vault_free(v) {
            return;
        }
        let Some(vp) = self.plan.vaults.get_mut(v) else {
            return;
        };
        let tried = vp.trying.take().is_some() && vp.salt.is_some();
        self.live.no_pass = (!tried && self.live.no_pass != Some(v)).then_some(v);
        if self.live.opening == Some(v) {
            self.live.opening = None;
            self.live.pass = None;
        }
        self.live.vault_why = None;
    }

    /// Whether vault `v`'s row offers what is left without its passphrase.
    pub(crate) fn without_passphrase(&self, v: usize) -> bool {
        self.live.no_pass == Some(v) && self.vault_free(v)
    }

    /// **A new vault beside it**, where the row offers it: vault `v` of the plan becomes a new one,
    /// written beside the file on the stick, which stays as it is, in Files too.
    pub(crate) fn new_beside(&mut self, v: usize) {
        if self.without_passphrase(v) {
            self.beside_it(v);
            self.live.not_it = None;
        }
    }

    /// **Use another stick**: back to Bring in the sticks for vault `v`'s places, where the vault is
    /// an existing one with no file chosen.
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
            let of_vault = s
                .target
                .place()
                .and_then(|p| self.plan.places.get(p))
                .is_some_and(|vs| vs.contains(&v));
            if of_vault {
                s.bound = None;
            }
        }
        self.step = Step::Sticks;
        self.live.enter();
        self.live.open = Some(Step::Sticks);
    }

    /// Whether vault `v` is a new one still to be made.
    pub(crate) fn to_make(&self, v: usize) -> bool {
        self.plan
            .vaults
            .get(v)
            .is_some_and(|vp| !vp.existing && !vp.found())
    }

    /// **Make {vault}**: Make a new vault opens on its own page with `name`, and the flow's page is
    /// shown again once it ends.
    pub(crate) fn create_vault(&mut self, v: usize, name: Text) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        if !self.vault_free(v) || !self.to_make(v) {
            return none;
        }
        self.live.creating = Some(v);
        self.live.opening = None;
        self.live.pass = None;
        none.change(FlowCreate { name }, v, |v, made| {
            FlowMsg::Own(Own::VaultMade(v, made))
        })
    }

    /// The vault made for vault `v`, the plan's from now by its file and identifier; one made whose
    /// unlock was left is opened from its row. None where Make a new vault was left.
    pub(crate) fn vault_made(&mut self, v: usize, made: Option<FlowMade>) {
        if self.live.creating != Some(v) {
            return;
        }
        self.live.creating = None;
        let Some(FlowMade { file, id, open }) = made else {
            return;
        };
        if let Some(open) = open {
            self.vault_opened(v, file, id, open);
        } else if let Some(vp) = self.plan.vaults.get_mut(v) {
            vp.file = Some(file);
            vp.salt = Some(id);
        }
    }

    /// The identifiers of the plan's vaults but `v`.
    fn other_salts(&self, v: usize) -> Vec<[u8; 32]> {
        let vaults = self.plan.vaults.iter().enumerate();
        vaults
            .filter(|(w, _)| *w != v)
            .filter_map(|(_, vp)| vp.salt)
            .collect()
    }

    /// The vault owner's answer to vault `v`'s unlock. A file that opened as another vault of the
    /// plan, or as one whose identifier differs from the one the plan knows, is not taken: "{file}
    /// is not {vault}". The vault owner has closed it again where this unlock opened it; one that
    /// was open before stays open. Otherwise the plan knows the vault by its file and identifier
    /// from now.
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
            Err(UnlockAnswer::Another) => return self.not_this_vault(v),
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
        if differs || self.other_salts(v).contains(&identifier) {
            return self.not_this_vault(v);
        }
        let Some(file) = self.vault_file(v).cloned() else {
            return;
        };
        self.vault_opened(v, file, identifier, id);
    }

    /// The file tried for vault `v` is another vault: it is given up and the row says so.
    fn not_this_vault(&mut self, v: usize) {
        let Some(file) = self.vault_file(v).cloned() else {
            return;
        };
        if let Some(vp) = self.plan.vaults.get_mut(v) {
            vp.trying = None;
        }
        self.live.opening = None;
        self.live.pass = None;
        self.live.not_it = Some((v, file));
    }

    /// Vault `v` of the plan is open: known by its file and its identifier from now.
    fn vault_opened(&mut self, v: usize, file: Text, identifier: [u8; 32], id: VaultId) {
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
