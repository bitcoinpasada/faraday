//! The Vaults card's presses (`docs/BACKUP-FLOW.md` §4.3): each existing vault of the plan is
//! tried with a vault file of the inbox or the outbox, opened, and unlocked by the vault owner
//! with the passphrase typed (`vaults::FlowUnlock`); the step goes on once every vault the plan
//! uses is open.

use faraday_kernel::feature::{UnlockAnswer, UnlockWhy};
use faraday_kernel::session::FileKind;
use faraday_kernel::vaults::FlowUnlock;
use faraday_kernel::{Ctx, FileId, FlowFx, FlowMsg, View};
use faraday_keys::vault::VaultId;
use faraday_pass_field as pass;
use faraday_port::event::Typed;
use faraday_text::Text;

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
            },
            v,
            |v, done| FlowMsg::Own(Own::Unlocked(v, done)),
        )
    }

    /// **I do not have its passphrase**: the file tried for vault `v` is given up, and its row
    /// offers a file again.
    pub(crate) fn no_passphrase(&mut self, v: usize) {
        if self.step != Step::Vaults || self.vault_open(v) || self.live.unlocking.is_some() {
            return;
        }
        if let Some(vp) = self.plan.vaults.get_mut(v) {
            vp.trying = None;
        }
        if self.live.opening == Some(v) {
            self.live.opening = None;
            self.live.pass = None;
        }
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
        let other = self
            .plan
            .vaults
            .iter()
            .enumerate()
            .any(|(w, vp)| w != v && vp.salt == Some(identifier));
        let differs = known.is_some_and(|k| k != identifier);
        let file = self.vault_file(v).cloned().unwrap_or_default();
        if other || differs {
            if let Some(vp) = self.plan.vaults.get_mut(v) {
                vp.trying = None;
            }
            self.live.opening = None;
            self.live.pass = None;
            self.live.not_it = Some((v, file));
            return;
        }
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
    }

    /// A vault the vault owner closed is not open for the flow any more.
    pub(crate) fn vault_closed(&mut self, id: VaultId) {
        self.live.opened.retain(|(_, o)| *o != id);
    }
}
