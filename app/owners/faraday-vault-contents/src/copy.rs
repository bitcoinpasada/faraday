//! Copy to another vault and Move to another vault (`docs/VAULT.md` §7.2): an item of the vault
//! shown, copied into another open vault. `main`'s `vault/copy.rs`, `related.rs` and the copy's
//! part of `vault/mod.rs`. The sheet lists the other open vaults, each with whether it can take the
//! item, worked out once when the sheet opens. The page never writes: the copy and the move go up
//! as an `Edit` (`Out::Edit`), the vault composite puts the record in the target and, for a move,
//! then takes the item out of the original, counting each vault only where the store took it. A
//! vault that is locked, or one not yet made, is reached through its unlock or its creation, the
//! item held from the press (`Wait`). A share of a set the target already holds is saved only after
//! **Continue** (`Hold`).

use faraday_kernel::{AtLock, Ctx, Effects, FileId, Holds, Public};
use faraday_keys::vault::{OpenVaults, Staged, VaultId, key_identity};
use faraday_port::ask::Memory as AskMemory;
use faraday_text::Text;
use faraday_vault::file::CEILING;
use faraday_vault::records::{field, kind};

use crate::edit::{self, Edit, Refused};
use crate::said::Said;
use crate::{Msg, Out, State};

/// The longest name a vault's label takes, bytes.
const LABEL_MAX: usize = 64;

/// Where a row sends the item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dest {
    /// An open vault.
    Open(VaultId),
    /// A vault this session knows and is locked, by its identifier.
    Locked([u8; 32]),
    /// A vault made for it.
    New,
}

/// Why a vault does not take the item, or why a copy or a move was not made. Plain facts: the words
/// are given where a `Show` is.
#[derive(Public)]
pub enum Cannot {
    /// The vault is open to read only.
    ReadOnly,
    /// The vault holds this item already.
    Same,
    /// The vault holds this key already (said by name).
    HoldsKey,
    /// More than the vault can hold.
    Full,
    /// The vault cannot be written as it is.
    Unwritable,
    /// Memory is short (`main`'s `short_text`).
    Short {
        /// The MiB the seal and the copy need.
        need: u32,
        /// The MiB this computer has free, once it answered; none where it does not say.
        free: Option<u32>,
    },
    /// A move would make a ring of vaults each to be sealed after the next: the original's name.
    Ring(Text),
    /// A locked vault whose file is not in Files.
    NoFile,
    /// The original changed since the sheet was made.
    Changed,
    /// Another sheet was open when the vault was unlocked.
    SheetUp,
}

impl Cannot {
    /// What an edit's refusal says; `None` for one that says nothing (the store took no edit).
    pub(crate) fn of(why: Refused, store: &OpenVaults, to: VaultId) -> Option<Cannot> {
        Some(match why {
            Refused::Holds => Cannot::HoldsKey,
            Refused::Full => Cannot::Full,
            Refused::Unwritable => Cannot::Unwritable,
            Refused::Short(len) => {
                let need = faraday_kernel::vaults::short_need_mib(store, to, len);
                Cannot::Short { need, free: None }
            }
            _ => return None,
        })
    }
}

/// One vault on the sheet.
pub(crate) struct Row {
    pub(crate) to: Dest,
    /// Its name; empty for a new vault.
    pub(crate) name: Text,
    /// Why it cannot take the item; `None` when it can.
    pub(crate) why: Option<Cannot>,
}

/// A vault this session knows that is locked, as the vault composite tells the page: by its
/// identifier, and the file in Files that unlocks it, if one is at hand.
#[derive(Clone)]
pub struct Locked {
    /// The vault's identifier.
    pub id: [u8; 32],
    /// The vault's name.
    pub name: Text,
    /// The file it was opened from, if one is in Files.
    pub file: Option<(FileId, Text)>,
}

/// The sheet while it is up.
pub(crate) struct CopyTo {
    pub(crate) from: VaultId,
    pub(crate) record: usize,
    /// The original's version when the sheet was made: the place is only good while the vault is as
    /// it was.
    pub(crate) version: u64,
    pub(crate) rows: Vec<Row>,
    /// The row waiting at the dialog (a move's always; a copy's when it leaves data behind).
    pub(crate) ask: Option<usize>,
    /// A move: the item leaves the vault it is in.
    pub(crate) mv: bool,
    pub(crate) from_name: Text,
    /// Whether the item carries data Faraday does not read.
    pub(crate) unread: bool,
    /// What a seed carries that the person may leave out of the copy: the field's number and
    /// whether it is kept.
    pub(crate) keeps: Vec<(u8, bool)>,
}

impl CopyTo {
    pub(crate) fn left_out(&self) -> Vec<u8> {
        without(&self.keeps)
    }

    /// The name of the vault the dialog is about.
    pub(crate) fn asked(&self) -> Option<&Text> {
        self.ask.and_then(|n| self.rows.get(n)).map(|r| &r.name)
    }
}

/// The item held for a vault to unlock or make, while it waits: the original is held by its place,
/// which is only good while the original is as it was, so any edit, seal or lock of it ends the
/// wait.
pub(crate) struct Wait {
    from: VaultId,
    pub(crate) version: u64,
    record: usize,
    mv: bool,
    from_name: Text,
    unread: bool,
    keeps: Vec<(u8, bool)>,
    /// The identifier of the vault it goes to; `None` for a new vault until it is made.
    pub(crate) to: Option<[u8; 32]>,
    pub(crate) new: bool,
    /// The kind and the item that were shown.
    view: (usize, Option<usize>),
}

/// The record of a share of a set the target holds, waiting for **Continue**. It may hold key
/// material: no `Clone`, no `Debug`, and it is wiped when it is dropped (the dialog is answered, the
/// page left, another vault's hold replaces it or a lock comes).
pub(crate) struct Hold {
    pub(crate) id: VaultId,
    pub(crate) name: Text,
    pub(crate) record: Staged,
    /// A move waiting on this answer: the original, its place there and its version, which is the
    /// one the place was taken at. The item leaves only if the original is still as it was.
    pub(crate) moved: Option<(VaultId, usize, u64)>,
}

/// An edit this page sent and has not been answered: the vault it was addressed to and the vault the
/// record goes into.
pub(crate) struct Sent {
    id: VaultId,
    to: VaultId,
}

/// Everything of copying that the page holds.
#[derive(Default)]
pub(crate) struct Copying {
    pub(crate) sheet: Option<CopyTo>,
    pub(crate) wait: Option<Wait>,
    pub(crate) hold: Option<Hold>,
    pub(crate) sent: Option<Sent>,
    /// The locked vaults the composite knows, and the items moved out of one vault into another and
    /// not sealed yet, as it last told the page.
    pub(crate) locked: Vec<Locked>,
    pub(crate) moved: Vec<(VaultId, VaultId)>,
}

impl Copying {
    /// The sheet and the dialog gone, nothing sent; the wait stays (it is of an unlock or a creation
    /// that the page was left for): `Msg::Ended` and leaving the page end it.
    pub(crate) fn drop_sheets(&mut self) {
        self.sheet = None;
        self.hold = None;
    }
}

impl AtLock for Copying {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            // A record waiting at the dialog may be a key.
            typed: self.hold.is_some(),
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = Copying::default();
    }
}

/// The fields a seed (key record) has that the copy may leave out, each kept.
fn keeps_of(store: &OpenVaults, from: VaultId, record: usize) -> Vec<(u8, bool)> {
    let Some(r) = store.records(from).get(record) else {
        return Vec::new();
    };
    if r.kind() != kind::KEY {
        return Vec::new();
    }
    [field::KEY_CODEX32, field::KEY_CHILD]
        .into_iter()
        .filter(|&n| r.has(n))
        .map(|n| (n, true))
        .collect()
}

/// The fields the choices leave out of the copy.
pub(crate) fn without(keeps: &[(u8, bool)]) -> Vec<u8> {
    keeps.iter().filter(|k| !k.1).map(|k| k.0).collect()
}

/// A vault's name: the label it carries, else the name its tab shows.
fn name_of(state: &State, store: &OpenVaults, id: VaultId) -> Text {
    store
        .records(id)
        .of(kind::SLOT_LABEL)
        .find_map(|(_, r)| r.public_text(field::LABEL))
        .filter(|l| !l.is_empty())
        .map(Text::of)
        .or_else(|| {
            state
                .place
                .each
                .iter()
                .find(|e| e.0 == id)
                .map(|e| e.1.clone())
        })
        .unwrap_or_default()
}

/// Whether moving an item from `from` into `to` would make a ring of vaults each waiting for the
/// next (no order seals them all safely): whether `from` is reached from `to` by following every
/// pair.
fn ring(moved: &[(VaultId, VaultId)], from: VaultId, to: VaultId) -> bool {
    let mut seen = vec![to];
    let mut at = 0;
    while let Some(&id) = seen.get(at) {
        if id == from {
            return true;
        }
        for &(o, t) in moved {
            if o == id && !seen.contains(&t) {
                seen.push(t);
            }
        }
        at += 1;
    }
    false
}

/// Costs a document write. Whether a new vault holds the item. The vault's name is not typed yet,
/// so it is judged with a name of the longest the document takes made of the one-byte character the
/// document writes longest (`&`, five bytes): a vault holds the item whatever name is typed.
fn fits(store: &OpenVaults, c: &faraday_crypto::work::Compute, staged: &Staged) -> bool {
    let longest = "&".repeat(LABEL_MAX);
    store.fits_new(c, &longest, CEILING, &[staged])
}

/// Costs a document write. The key records of `to` are worked out for their identity, a PBKDF2 and
/// two curve multiplications each. Why open vault `to` cannot take the item at place `record` of
/// vault `from`, or `None` when it can.
fn judge(
    state: &State,
    cx: &Ctx<'_>,
    (from, record): (VaultId, usize),
    (to, from_name): (VaultId, &Text),
    mv: bool,
    staged: &Staged,
) -> Option<Cannot> {
    let store = cx.view.vaults.open();
    let (c, network) = (cx.compute, cx.view.mode.network);
    if store.read_only(to).is_some() {
        Some(Cannot::ReadOnly)
    } else if store.holds_same(from, record, to, |r| key_identity(c, network, r)) {
        Some(Cannot::Same)
    } else if let Some(why) = edit::room(store, c, to, staged) {
        Some(Cannot::of(why, store, to).unwrap_or(Cannot::Unwritable))
    } else if mv && ring(&state.copy.moved, from, to) {
        Some(Cannot::Ring(from_name.clone()))
    } else {
        None
    }
}

/// Costs what `judge` costs for each open vault, and a document write for the new vault. Every row
/// of the sheet judged on what will be written.
fn rejudge(state: &mut State, cx: &Ctx<'_>, staged: &Staged) {
    let Some(s) = state.copy.sheet.as_ref() else {
        return;
    };
    let (from, record, mv, from_name) = (s.from, s.record, s.mv, s.from_name.clone());
    let whys: Vec<Option<Option<Cannot>>> = s
        .rows
        .iter()
        .map(|r| match r.to {
            Dest::Open(to) => Some(judge(
                state,
                cx,
                (from, record),
                (to, &from_name),
                mv,
                staged,
            )),
            Dest::New => {
                Some((!fits(cx.view.vaults.open(), cx.compute, staged)).then_some(Cannot::Full))
            }
            Dest::Locked(_) => None,
        })
        .collect();
    if let Some(s) = state.copy.sheet.as_mut() {
        for (r, why) in s.rows.iter_mut().zip(whys) {
            if let Some(why) = why {
                r.why = why;
            }
        }
    }
}

/// The free memory asked for, where a row of the sheet says memory is short and not yet beside what
/// is free.
pub(crate) fn rows_short(state: &State) -> Effects<Msg, Out> {
    let short = state.copy.sheet.as_ref().is_some_and(|s| {
        s.rows
            .iter()
            .any(|r| matches!(r.why, Some(Cannot::Short { free: None, .. })))
    });
    if short {
        Effects::none().ask(AskMemory, false, |_, free| Msg::CopyFree(free))
    } else {
        Effects::none()
    }
}

/// What this computer has free, said on the rows it is short for.
pub(crate) fn rows_free(state: &mut State, now: Option<u32>) {
    let rows = state.copy.sheet.iter_mut().flat_map(|s| s.rows.iter_mut());
    for r in rows {
        if let Some(Cannot::Short { free, .. }) = &mut r.why {
            *free = now;
        }
    }
}

/// What a copy not made leaves said: at once, or for want of memory once this computer answers
/// what it has free.
fn not_made(said: Said) -> Effects<Msg, Out> {
    match &said {
        Said::CopyRefused {
            why: Cannot::Short { .. },
            ..
        }
        | Said::Put {
            why: Cannot::Short { .. },
            ..
        } => Effects::none().ask(AskMemory, said, |said, free| {
            Msg::CopyShort(Box::new(said), free)
        }),
        _ => Effects::none().note(said),
    }
}

/// The refusal that waited for what this computer has free, said beside it.
pub(crate) fn short_said(mut said: Said, now: Option<u32>) -> Effects<Msg, Out> {
    if let Said::CopyRefused {
        why: Cannot::Short { free, .. },
        ..
    }
    | Said::Put {
        why: Cannot::Short { free, .. },
        ..
    } = &mut said
    {
        *free = now;
    }
    Effects::none().note(said)
}

/// Costs a document write for each other open vault. Opens the sheet for the item shown, with
/// whether each other open vault takes it. A move is not offered from a read-only vault.
pub(crate) fn open(state: &mut State, mv: bool, cx: &Ctx<'_>) {
    let (Some(from), Some(record)) = (state.current(), state.place.item) else {
        return;
    };
    if !state.is_up() || state.place.aside || state.sheet_is_up() || state.copy.hold.is_some() {
        return;
    }
    let store = cx.view.vaults.open();
    if mv && store.read_only(from).is_some() {
        return;
    }
    let keeps = keeps_of(store, from, record);
    let Some(staged) = store.stage(from, record, &without(&keeps), cx.view.mode.online) else {
        return;
    };
    let from_name = name_of(state, store, from);
    let mut rows: Vec<Row> = Vec::new();
    for &(id, _) in state.place.each.iter().filter(|e| e.0 != from) {
        rows.push(Row {
            to: Dest::Open(id),
            name: name_of(state, store, id),
            why: judge(state, cx, (from, record), (id, &from_name), mv, &staged),
        });
    }
    // Each vault known and locked: its file in Files is what unlocks it.
    for l in &state.copy.locked {
        rows.push(Row {
            to: Dest::Locked(l.id),
            name: l.name.clone(),
            why: l.file.is_none().then_some(Cannot::NoFile),
        });
    }
    rows.push(Row {
        to: Dest::New,
        name: Text::new(),
        why: (!fits(store, cx.compute, &staged)).then_some(Cannot::Full),
    });
    state.hide_secrets();
    state.loads.drop_prompt();
    state.copy.sheet = Some(CopyTo {
        from,
        record,
        version: store.version(from),
        rows,
        ask: None,
        mv,
        from_name,
        unread: store.carries_unread(from, record),
        keeps,
    });
}

/// Costs a document write for each open vault and each size tried. Choice `k` pressed: kept or left
/// out, and every row judged again on what will be written.
pub(crate) fn keep(state: &mut State, k: usize, cx: &Ctx<'_>) {
    let Some(s) = state.copy.sheet.as_mut() else {
        return;
    };
    if s.ask.is_some() {
        return;
    }
    let Some(t) = s.keeps.get_mut(k) else {
        return;
    };
    t.1 = !t.1;
    let (from, record, left) = (s.from, s.record, without(&s.keeps));
    let Some(staged) = cx
        .view
        .vaults
        .open()
        .stage(from, record, &left, cx.view.mode.online)
    else {
        return;
    };
    rejudge(state, cx, &staged);
}

/// Costs what `make` and `new_for` cost. Row `n` pressed: the copy is made, or, where the entry carries data Faraday does not read, the
/// dialog says so first. A dimmed row takes no press.
pub(crate) fn pick(state: &mut State, n: usize, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(s) = state.copy.sheet.as_ref() else {
        return Effects::none();
    };
    let Some(row) = s.rows.get(n).filter(|r| r.why.is_none()) else {
        return Effects::none();
    };
    if s.ask.is_some() {
        return Effects::none();
    }
    match row.to {
        Dest::Open(_) => {}
        Dest::Locked(id) => return unlock_for(state, id, cx),
        Dest::New => return new_for(state, cx),
    }
    if s.mv || s.unread {
        if let Some(s) = state.copy.sheet.as_mut() {
            s.ask = Some(n);
        }
        return Effects::none();
    }
    make(state, n, cx)
}

/// The dialog's **Copy** or **Move**.
pub(crate) fn go(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match state.copy.sheet.as_ref().and_then(|s| s.ask) {
        Some(n) => make(state, n, cx),
        None => Effects::none(),
    }
}

/// Costs a stage of the record and a look for a share of its set. Copies the item to row `n`'s vault and closes the sheet: a record that has a share of its set
/// in the target waits at a dialog, any other goes up as an edit. The secrets are copied inside
/// `faraday-keys`.
fn make(state: &mut State, n: usize, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(s) = state.copy.sheet.take() else {
        return Effects::none();
    };
    let Some(row) = s.rows.get(n) else {
        return Effects::none();
    };
    let Dest::Open(to) = row.to else {
        return Effects::none();
    };
    let store = cx.view.vaults.open();
    if !state.place.each.iter().any(|e| e.0 == to) || store.facts(to).is_none() {
        return Effects::none();
    }
    let name = name_of(state, store, to);
    // The item is held by its place: only the original as it was when the sheet was made has the
    // same item there.
    let Some(staged) = (store.version(s.from) == s.version)
        .then(|| store.stage(s.from, s.record, &s.left_out(), cx.view.mode.online))
        .flatten()
    else {
        return Effects::none().note(Said::CopyRefused {
            mv: s.mv,
            name,
            why: Cannot::Changed,
        });
    };
    // A share of a set held: the person decides.
    if store.relates(to, &staged) {
        let moved = s.mv.then_some((s.from, s.record, s.version));
        state.copy.hold = Some(Hold {
            id: to,
            name,
            record: staged,
            moved,
        });
        return Effects::none();
    }
    send(
        state,
        to,
        staged,
        s.mv.then_some((s.from, s.record, s.version)),
    )
}

/// The record goes up as an edit: a copy into `to`, or a move of the item at place `at` of vault
/// `from` as it was at `version`.
fn send(
    state: &mut State,
    to: VaultId,
    record: Staged,
    moved: Option<(VaultId, usize, u64)>,
) -> Effects<Msg, Out> {
    match moved {
        Some((from, at, version)) => {
            state.copy.sent = Some(Sent { id: from, to });
            Effects::none().out(Out::Edit(
                from,
                Box::new(Edit::Move {
                    to,
                    at,
                    version,
                    record,
                }),
            ))
        }
        None => {
            state.copy.sent = Some(Sent { id: to, to });
            Effects::none().out(Out::Edit(to, Box::new(Edit::Copy(record))))
        }
    }
}

/// The sheet closed: nothing is copied.
pub(crate) fn close(state: &mut State) {
    state.copy.sheet = None;
}

/// The dialog's **Continue** (`go`) or **Cancel**: what waits is saved, or dropped (and wiped).
pub(crate) fn save_also(state: &mut State, go: bool, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(hold) = state.copy.hold.take() else {
        return Effects::none();
    };
    if !go {
        return Effects::none();
    }
    let open = state.place.each.iter().any(|e| e.0 == hold.id)
        && cx.view.vaults.open().facts(hold.id).is_some();
    if !open {
        return Effects::none();
    }
    send(state, hold.id, hold.record, hold.moved)
}

/// What came of the edit this page sent: the record is in, or it is refused with its reason. `None`
/// where the answer is not one this page waits for.
pub(crate) fn answered(
    state: &mut State,
    id: VaultId,
    done: &Result<edit::Done, Refused>,
    cx: &Ctx<'_>,
) -> Option<Effects<Msg, Out>> {
    let sent = state.copy.sent.take_if(|s| s.id == id)?;
    let name = name_of(state, cx.view.vaults.open(), sent.to);
    Some(match done {
        Ok(edit::Done::Copied) => Effects::none().note(Said::Copied(name)),
        Ok(edit::Done::Moved { left, .. }) => {
            if *left {
                // The records of the original moved up: nothing that named one by its place stays.
                state.loads.drop_vault(id);
                state.export.drop_vault(id);
                state.hide_secrets();
                if state.current() == Some(id) {
                    state.place.item = None;
                }
                Effects::none().note(Said::Moved(name))
            } else {
                // The original changed meanwhile: the record is a copy, and is said to be one.
                Effects::none().note(Said::Copied(name))
            }
        }
        Ok(_) => return None,
        Err(why) => match Cannot::of(*why, cx.view.vaults.open(), sent.to) {
            Some(why) => not_made(Said::Put { name, why }),
            None => Effects::none(),
        },
    })
}

/// Takes the sheet's state into a wait for vault `to` (a new vault when `None`) and closes the
/// sheet.
fn hold(state: &mut State, to: Option<[u8; 32]>, cx: &Ctx<'_>) -> bool {
    let Some(s) = state.copy.sheet.take() else {
        return false;
    };
    let version = cx.view.vaults.open().version(s.from);
    state.copy.wait = Some(Wait {
        from: s.from,
        version,
        record: s.record,
        mv: s.mv,
        from_name: s.from_name,
        unread: s.unread,
        keeps: s.keeps,
        to,
        new: to.is_none(),
        view: (state.place.category, state.place.item),
    });
    true
}

/// Whether an item waits for a vault to be unlocked or made: that Unlock goes back to the item.
pub fn item_waits(state: &State) -> bool {
    state.copy.wait.is_some()
}

/// The locked vault `id` pressed: its unlock, the item waiting. Nothing is held if its file is no
/// longer at hand.
fn unlock_for(state: &mut State, id: [u8; 32], cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some((file, name)) = state
        .copy
        .locked
        .iter()
        .find(|l| l.id == id)
        .and_then(|l| l.file.clone())
    else {
        return Effects::none();
    };
    if hold(state, Some(id), cx) {
        return Effects::none().out(Out::Unlock(file, name));
    }
    Effects::none()
}

/// Costs a document write. **New vault with this item** pressed: Create a vault, when the item fits
/// one. The wait is taken after Create is asked, which is a form of its own.
fn new_for(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some((from, record, left)) = state
        .copy
        .sheet
        .as_ref()
        .map(|s| (s.from, s.record, s.left_out()))
    else {
        return Effects::none();
    };
    let store = cx.view.vaults.open();
    let Some(staged) = store.stage(from, record, &left, cx.view.mode.online) else {
        return Effects::none();
    };
    if !fits(store, cx.compute, &staged) {
        return Effects::none();
    }
    // The item's public title, for Make a new vault's "Then:" chip; none for an item without one.
    let title = store
        .records(from)
        .get(record)
        .and_then(crate::kinds::public_title)
        .filter(|t| !t.is_empty())
        .map(Text::of);
    hold(state, None, cx);
    Effects::none().out(Out::Create(title))
}

/// The vault was made: the item goes to it, so its Unlock opens, the vault left locked, and the item
/// is put in once the person has unlocked it with the passphrase typed twice.
pub(crate) fn made(state: &mut State, vault_id: [u8; 32]) {
    if let Some(w) = state.copy.wait.as_mut().filter(|w| w.new && w.to.is_none()) {
        w.to = Some(vault_id);
    }
}

/// Costs what `judge` and `make` cost. A vault was just opened: if it is the one an item waits for, the item is judged as for an open
/// vault, and the copy is made, or the move's dialog put up, or a toast says why nothing is made. A
/// wait for another vault ends.
pub(crate) fn unlocked(state: &mut State, id: VaultId, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(w) = state.copy.wait.take() else {
        return Effects::none();
    };
    let store = cx.view.vaults.open();
    if store.vault_id(id) != w.to {
        return Effects::none();
    }
    let name = name_of(state, store, id);
    // The original must be open, and as it was when the row was pressed: it holds the item by its
    // place.
    if !state.place.each.iter().any(|e| e.0 == w.from) || store.facts(w.from).is_none() {
        return Effects::none();
    }
    let refused = |why: Cannot| {
        not_made(Said::CopyRefused {
            mv: w.mv,
            name: name.clone(),
            why,
        })
    };
    if store.version(w.from) != w.version {
        return refused(Cannot::Changed);
    }
    if state.sheet_is_up() || state.copy.hold.is_some() {
        return refused(Cannot::SheetUp);
    }
    // The original's tab and the kind and item that were shown.
    if let Some(at) = state.place.each.iter().position(|e| e.0 == w.from) {
        state.place.at = at;
        state.place.up = true;
        state.place.category = w.view.0;
        state.place.item = w.view.1;
        state.place.aside = false;
        state.place.forget_query();
        state.place.typing = false;
    }
    let Some(staged) = store.stage(w.from, w.record, &without(&w.keeps), cx.view.mode.online)
    else {
        return Effects::none();
    };
    if let Some(why) = judge(
        state,
        cx,
        (w.from, w.record),
        (id, &w.from_name),
        w.mv,
        &staged,
    ) {
        return refused(why);
    }
    let ask = (w.mv || w.unread).then_some(0);
    state.copy.sheet = Some(CopyTo {
        from: w.from,
        record: w.record,
        version: w.version,
        rows: vec![Row {
            to: Dest::Open(id),
            name,
            why: None,
        }],
        ask,
        mv: w.mv,
        from_name: w.from_name,
        unread: w.unread,
        keeps: w.keeps,
    });
    if ask.is_some() {
        Effects::none()
    } else {
        make(state, 0, cx)
    }
}

/// A vault was closed: the sheet and the dialog that name it, and the wait for it, end with no word.
pub(crate) fn closed(state: &mut State, id: VaultId) {
    if state
        .copy
        .sheet
        .as_ref()
        .is_some_and(|s| s.from == id || s.rows.iter().any(|r| r.to == Dest::Open(id)))
    {
        state.copy.sheet = None;
    }
    // A move whose original closed meanwhile is saved as the copy it has become.
    if state.copy.hold.as_ref().is_some_and(|h| h.id == id) {
        state.copy.hold = None;
    }
    if state.copy.wait.as_ref().is_some_and(|w| w.from == id) {
        state.copy.wait = None;
    }
    state.copy.moved.retain(|&(o, t)| o != id && t != id);
}
