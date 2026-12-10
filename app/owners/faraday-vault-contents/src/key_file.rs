//! The open vault's ⋮ (`main`'s `vault/more.rs`, `docs/VAULT.md` §3.2, §8): **Key file**, a menu
//! of one line, then a dialog of three rows that each act at once: **Make a key file**, **Choose
//! a file** and **Remove key file**. A key file is a change the next seal writes; it is counted
//! for the lock by the store (`OpenVaults::rekeyed`), as a new passphrase is.
//!
//! **Make** draws its 32 bytes from the session (`Draw`, never collected passively), the vault
//! composite, which alone holds the store `&mut`, makes the key and its KeePass document
//! ([`apply_key_file`]), and the page puts the `.keyx` in the Outbox as a secret let out (`main`'s
//! `outbox_secret(OutReason::KeyFile)`) under the vault's name, never over a file there. If it
//! cannot be kept, no key file is pending. A file **chosen** is read at the press, a refused one
//! named with nothing changed, and its copy leaves Files once the seal that writes it succeeds
//! (the composite's, `faraday-vaults`).

use faraday_crypto::Zeroizing;
use faraday_kernel::session::{Admit, Consent, Draw, NoRandomness, PutOutbox, TakeFile};
use faraday_kernel::{AtLock, Ctx, Effects, FileId, HoldDone, Holds, View};
use faraday_keys::Refusal;
use faraday_keys::session::{Part, Reveal};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_vault::kdbx::keyfile::KeyFileError;

use crate::said::{KeyWhy, Said};
use crate::{Msg, Out, State};

/// Which of the open vault's ⋮ screens is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum More {
    /// The menu: one line, **Key file**.
    Menu,
    /// **Key file**: the dialog.
    Key,
    /// **Choose a file**: the list of files in Files.
    Pick,
    /// **Make a key file**: the hold that saves its file without encryption (F129), asked before
    /// the key is drawn.
    Hold,
}

/// What the page asks the store of a vault's key file. It holds a key or a file's bytes: no
/// `Clone`, no `Debug`, and each wipes when it drops.
pub enum KeyEdit {
    /// The next seal writes a key file of these 32 bytes, drawn for it, and its document leaves.
    Make(Zeroizing<[u8; 32]>),
    /// The next seal writes the key of this file of Files, the bytes of which are these.
    Choose {
        /// The bytes of the key file.
        key: Bytes,
        /// The file in Files they came from.
        file: FileId,
    },
    /// The next seal writes none.
    Remove,
    /// The key file made is taken back: its document could not be kept.
    Unmake,
}

/// What a key file edit did.
pub enum KeyApplied {
    /// The key was made: its KeePass document, for the Outbox.
    Made(Zeroizing<Vec<u8>>),
    /// The file's key is the next seal's.
    Chosen(FileId),
    /// The next seal writes no key file.
    Removed,
    /// The key file made is taken back.
    Unmade,
}

/// Why a key file edit was not made. Nothing changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyRefused {
    /// No such vault is open, or it is read-only or sealing: the store takes no edit of it.
    Locked,
    /// The made key's document could not be taken: no key file is pending.
    NotKept,
    /// The file chosen is not a key file.
    File(KeyFileError),
}

/// Costs a SHA-256 of a chosen file. Makes `edit` on open vault `id`: what the vault composite
/// calls with the store. No edit counts as a change of the vault: the store counts a key file
/// waiting for its seal (`OpenVaults::rekeyed`), and one taken back leaves none.
#[expect(
    clippy::disallowed_methods,
    reason = "a made key file's document leaves its guard here, for the Outbox: the reveal named OutboxFile (docs/KEYS.md)"
)]
pub fn apply_key_file(
    store: &mut OpenVaults,
    id: VaultId,
    edit: KeyEdit,
) -> Result<KeyApplied, KeyRefused> {
    if store.facts(id).is_none() || store.read_only(id).is_some() || store.is_locked(id) {
        // A made key whose document could not be put in the Outbox is taken back where it can be.
        if let KeyEdit::Unmake = edit {
            store.unmake_key_file(id);
        }
        return Err(KeyRefused::Locked);
    }
    match edit {
        KeyEdit::Make(random) => {
            if !store.make_key_file(id, &random) {
                return Err(KeyRefused::Locked);
            }
            match store.key_file_document(id, Reveal::OutboxFile(Part::KeyFile)) {
                Some(held) => Ok(KeyApplied::Made(held.release())),
                None => {
                    store.unmake_key_file(id);
                    Err(KeyRefused::NotKept)
                }
            }
        }
        KeyEdit::Choose { key, file } => match store.set_key_file_from(id, key.expose()) {
            Ok(true) => Ok(KeyApplied::Chosen(file)),
            Ok(false) => Err(KeyRefused::Locked),
            Err(e) => Err(KeyRefused::File(e)),
        },
        KeyEdit::Remove => {
            if store.set_key_file(id, None) {
                Ok(KeyApplied::Removed)
            } else {
                Err(KeyRefused::Locked)
            }
        }
        KeyEdit::Unmake => {
            store.unmake_key_file(id);
            Ok(KeyApplied::Unmade)
        }
    }
}

/// What a draw, a read or a write of the key file is waiting for.
enum Stage {
    /// The 32 bytes of a key.
    Draw,
    /// The chosen file's bytes, and its name.
    Read(FileId, Text),
    /// The store's answer to an edit.
    Edit(Option<Text>),
    /// The `.keyx` put in the Outbox.
    Put,
    /// The key taken back, for want of a place for its document.
    Undo,
}

struct Wait {
    ticket: u32,
    vault: VaultId,
    stage: Stage,
}

/// The ⋮'s state: the screen up and the step under way. It holds no key: a key lives only in the
/// message that carries it from the draw to the store.
#[derive(Default)]
pub(crate) struct KeyFiles {
    pub(crate) more: Option<More>,
    /// The hold completed for the key file under way (`Ctx::hold`): the one Outbox put it ends in
    /// takes it, and nothing else does. Not kept past a lock, a cancel or the put.
    held: Option<HoldDone>,
    ticket: u32,
    wait: Option<Wait>,
}

impl AtLock for KeyFiles {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: false,
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = KeyFiles::default();
    }
}

impl KeyFiles {
    /// Whether a step is waiting for an answer.
    pub(crate) fn busy(&self) -> bool {
        self.wait.is_some()
    }

    /// The page is left: the screens and the step go; an answer that comes finds none.
    pub(crate) fn drop_all(&mut self) {
        let ticket = self.ticket;
        *self = KeyFiles::default();
        self.ticket = ticket;
    }

    fn begin(&mut self, vault: VaultId, stage: Stage) -> u32 {
        self.ticket = self.ticket.wrapping_add(1);
        self.wait = Some(Wait {
            ticket: self.ticket,
            vault,
            stage,
        });
        self.ticket
    }

    /// Whether step `ticket` is the taking back of a key.
    pub(crate) fn undoing(&self, ticket: u32) -> bool {
        self.wait
            .as_ref()
            .is_some_and(|w| w.ticket == ticket && matches!(w.stage, Stage::Undo))
    }

    /// Vault `id` closed: a step of its own goes, and its screens.
    pub(crate) fn drop_vault(&mut self, id: VaultId) {
        if self.wait.as_ref().is_some_and(|w| w.vault == id) {
            self.wait = None;
        }
        self.more = None;
    }

    fn take(&mut self, ticket: u32) -> Option<Wait> {
        self.wait.take_if(|w| w.ticket == ticket)
    }
}

/// The vault shown where its key file may be changed: not read-only, not sealing.
pub(crate) fn target(state: &State, view: &View<'_>) -> Option<VaultId> {
    let id = state.current()?;
    let store = view.vaults.open();
    (store.facts(id).is_some() && store.read_only(id).is_none() && !store.is_locked(id))
        .then_some(id)
}

/// The ⋮: its menu.
pub(crate) fn ask(state: &mut State, cx: &Ctx<'_>) {
    if target(state, &cx.view).is_none() || state.sheet_is_up() || state.forms.form.is_some() {
        return;
    }
    state.hide_secrets();
    state.key.more = Some(More::Menu);
}

/// **Key file**: the dialog.
pub(crate) fn key_ask(state: &mut State, cx: &Ctx<'_>) {
    if state.key.more.is_some() && target(state, &cx.view).is_some() {
        state.key.more = Some(More::Key);
    }
}

/// The dialog is given up, whichever way.
pub(crate) fn cancel(state: &mut State) {
    state.key.more = None;
    state.key.held = None;
}

/// **Make a key file**: the hold that saves its file without encryption is asked first.
pub(crate) fn make(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if target(state, &cx.view).is_some() && state.key.more == Some(More::Key) && !state.key.busy() {
        state.key.more = Some(More::Hold);
    }
    Effects::none()
}

/// The name `{stem}.keyx` in the Outbox: a number after the stem where another file of Files or
/// the Outbox has it, so no file is replaced (`faraday_vault::file::free_keyx`).
fn free_keyx(view: &View<'_>, vault_file: &str) -> Text {
    faraday_vault::file::free_keyx(vault_file, |n| {
        view.session
            .outbox()
            .iter()
            .chain(view.session.inbox())
            .any(|f| f.name.as_str().eq_ignore_ascii_case(n))
    })
}

/// The name the key file made for vault `id` will be put under, for the hold that asks first.
pub(crate) fn keyx_name(state: &State, view: &View<'_>, id: VaultId) -> Option<Text> {
    let file = state.place.each.iter().find(|e| e.0 == id)?;
    Some(free_keyx(view, file.1.as_str()))
}

/// The hold of **Make a key file** completed: 32 bytes are drawn from the session.
pub(crate) fn hold(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(id) = target(state, &cx.view).filter(|_| state.key.more == Some(More::Hold)) else {
        return Effects::none();
    };
    if state.key.busy() {
        return Effects::none();
    }
    // Only the press of a hold held to its end lends one: any other makes nothing.
    let Some(held) = cx.hold() else {
        return Effects::none();
    };
    state.key.more = None;
    state.key.held = Some(held);
    let ticket = state.key.begin(id, Stage::Draw);
    Effects::none().change(
        Draw {
            what: "vault key file",
            n: 32,
        },
        ticket,
        Msg::KeyDrew,
    )
}

/// The draw answered: the 32 bytes go to the store, in a wiping array of their own.
pub(crate) fn drew(
    state: &mut State,
    ticket: u32,
    drew: Result<Bytes, NoRandomness>,
) -> Effects<Msg, Out> {
    let Some(wait) = state
        .key
        .take(ticket)
        .filter(|w| matches!(w.stage, Stage::Draw))
    else {
        return Effects::none();
    };
    let bytes = match drew {
        Ok(bytes) if bytes.expose().len() == 32 => bytes,
        _ => {
            state.key.held = None;
            return Effects::none().note(Said::NoRandomness);
        }
    };
    let mut random = Zeroizing::new([0u8; 32]);
    random.copy_from_slice(bytes.expose());
    drop(bytes);
    edit(state, wait.vault, Stage::Edit(None), KeyEdit::Make(random))
}

fn edit(state: &mut State, vault: VaultId, stage: Stage, edit: KeyEdit) -> Effects<Msg, Out> {
    let ticket = state.key.begin(vault, stage);
    Effects::none().out(Out::KeyFile(ticket, vault, Box::new(edit)))
}

/// **Choose a file**: the list of the files in Files that are not vaults.
pub(crate) fn choose(state: &mut State, cx: &Ctx<'_>) {
    if target(state, &cx.view).is_some() && state.key.more == Some(More::Key) {
        state.key.more = Some(More::Pick);
    }
}

/// A file of the list: its bytes are read now.
pub(crate) fn pick(state: &mut State, file: FileId, name: Text, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(id) = target(state, &cx.view).filter(|_| state.key.more == Some(More::Pick)) else {
        return Effects::none();
    };
    // Only a file that is in Files and is not a vault.
    let listed = cx
        .view
        .session
        .inbox()
        .iter()
        .any(|f| f.id == file && f.kind != faraday_kernel::session::FileKind::Vault);
    if !listed || state.key.busy() {
        return Effects::none();
    }
    state.key.more = None;
    let used = name.clone();
    let ticket = state.key.begin(id, Stage::Read(file, name));
    Effects::none()
        .change(TakeFile(file), ticket, |ticket, got| {
            Msg::KeyRead(ticket, got)
        })
        .out(Out::KeyFileUsed(used))
}

/// The chosen file's bytes: a refused one is named with nothing changed.
pub(crate) fn read(
    state: &mut State,
    ticket: u32,
    got: Result<Bytes, Refusal>,
) -> Effects<Msg, Out> {
    let Some(wait) = state.key.take(ticket) else {
        return Effects::none();
    };
    let Stage::Read(file, name) = wait.stage else {
        return Effects::none();
    };
    match got {
        Ok(key) => edit(
            state,
            wait.vault,
            Stage::Edit(Some(name)),
            KeyEdit::Choose { key, file },
        ),
        Err(_) => Effects::none().note(Said::KeyFileGone(name)),
    }
}

/// **Remove key file**: the next seal writes none.
pub(crate) fn remove(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(id) = target(state, &cx.view).filter(|_| state.key.more == Some(More::Key)) else {
        return Effects::none();
    };
    if state.key.busy() || cx.view.vaults.open().needs(id) != Some(true) {
        return Effects::none();
    }
    state.key.more = None;
    edit(state, id, Stage::Edit(None), KeyEdit::Remove)
}

/// The store's answer to an edit of the key file.
pub(crate) fn applied(
    state: &mut State,
    ticket: u32,
    done: Result<KeyApplied, KeyRefused>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(wait) = state.key.take(ticket) else {
        return Effects::none();
    };
    let Stage::Edit(name) = wait.stage else {
        return Effects::none();
    };
    match done {
        Ok(KeyApplied::Made(document)) => {
            // The document moves into the Outbox's write: the one copy, wiped as it drops.
            let Some(file) = state
                .place
                .each
                .iter()
                .find(|e| e.0 == wait.vault)
                .map(|e| e.1.clone())
            else {
                return undo(state, wait.vault);
            };
            let keyx = free_keyx(&cx.view, file.as_str());
            let mut document = document;
            let bytes = Bytes::new(core::mem::take(&mut *document));
            // The hold just completed is for this key file and no other.
            let Some(held) = state.key.held.take() else {
                return undo(state, wait.vault);
            };
            let consent = Consent::held(cx.compute, &held, bytes.expose().as_slice());
            let ticket = state.key.begin(wait.vault, Stage::Put);
            Effects::none().change(
                PutOutbox {
                    name: keyx,
                    bytes,
                    // A key file is a secret let out, held for first (F129).
                    admit: Admit::Held(consent),
                },
                ticket,
                Msg::KeyPut,
            )
        }
        Ok(KeyApplied::Chosen(_) | KeyApplied::Removed) => {
            Effects::none().note(Said::KeyFileNextSeal)
        }
        Ok(KeyApplied::Unmade) => Effects::none(),
        Err(KeyRefused::NotKept) => Effects::none().note(Said::KeyNotKept),
        Err(KeyRefused::File(e)) => Effects::none().note(Said::KeyFileRefused {
            why: KeyWhy::of(e),
            name: name.unwrap_or_default(),
        }),
        Err(KeyRefused::Locked) => Effects::none(),
    }
}

/// The key made cannot be kept: it is taken back.
fn undo(state: &mut State, vault: VaultId) -> Effects<Msg, Out> {
    state.key.held = None;
    let ticket = state.key.begin(vault, Stage::Undo);
    Effects::none().out(Out::KeyFile(ticket, vault, Box::new(KeyEdit::Unmake)))
}

/// The `.keyx` put in the Outbox, or refused: a key file that is not kept is taken back, so that
/// the next seal writes the vault's own components and not a key with no document.
pub(crate) fn put(
    state: &mut State,
    ticket: u32,
    done: Result<FileId, Refusal>,
) -> Effects<Msg, Out> {
    let Some(wait) = state.key.take(ticket) else {
        return Effects::none();
    };
    let Stage::Put = wait.stage else {
        return Effects::none();
    };
    match done {
        Ok(file) => Effects::none()
            .out(Out::KeyPending(wait.vault, file))
            .note(Said::KeyFileNextSeal),
        Err(_) => undo(state, wait.vault),
    }
}

/// The store took the key back.
pub(crate) fn undone(state: &mut State, ticket: u32) -> Effects<Msg, Out> {
    match state.key.take(ticket) {
        Some(Wait {
            stage: Stage::Undo, ..
        }) => Effects::none().note(Said::KeyNotKept),
        _ => Effects::none(),
    }
}
