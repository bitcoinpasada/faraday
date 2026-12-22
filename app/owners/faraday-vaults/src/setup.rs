//! A TOTP setup code or vault entries a scan read on another page, put in a vault by the read
//! card's way over (`docs/SCANNING.md` §5.3; `main`'s `vault_scanned_entry`): in the open vault it
//! named at once, or in the vault on a file once that is unlocked (`main`'s `read_carried_land`).
//! The code carried lives only while that file's Unlock is on show.

use faraday_kernel::feature::{SetupAnswer, SetupInto};
use faraday_kernel::vaults::{self, PutRefusal};
use faraday_kernel::{AtLock, Ctx, Effects, Feature, FileId, Line, Public, Show, Ticket, Worded};
use faraday_keys::vault::{Room, Staged, VaultId};
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::entries;
use faraday_vault::records::Record;

use crate::save::Unsaved;
use crate::update::{ENTRIES, open_file, put_staged, put_told};
use crate::{Msg, Out, State, Vaults};

/// The code carried through an unlock, and the vault file it goes into.
#[derive(Default, AtLock)]
pub(crate) struct Carried {
    /// The code, as text's bytes.
    #[lock(typed)]
    code: Option<Bytes>,
    #[lock(public)]
    file: Option<FileId>,
}

impl Carried {
    fn new(file: FileId, text: &SecretText) -> Carried {
        Carried {
            code: Some(Bytes::new(text.as_str().as_bytes().to_vec())),
            file: Some(file),
        }
    }

    /// The code goes, wiped: the unlock it waited for ended without the vault.
    pub(crate) fn drop_code(&mut self) {
        *self = Carried::default();
    }

    /// The code, where the vault opened came from the file it waits for; one that waits for
    /// another file goes, wiped.
    pub(crate) fn take_for(&mut self, file: FileId) -> Option<SecretText> {
        let Carried { code, file: waits } = core::mem::take(self);
        let code = code.filter(|_| waits == Some(file))?;
        core::str::from_utf8(code.expose()).ok().map(SecretText::of)
    }
}

/// This many entries were added.
#[derive(Public)]
pub(crate) struct Added(usize);

impl Worded for Added {
    fn words(&self, _show: &Show<'_>) -> Line {
        Line::Filled(Text::fill(
            EN.vaults_added,
            &[
                &Text::num(self.0 as u64),
                if self.0 == 1 {
                    EN.vaults_entry_inline
                } else {
                    EN.vaults_entries_inline
                },
            ],
        ))
    }
}

/// Why the vault owner takes none of a setup code or entries: the card that offered them stays up.
#[derive(Public)]
pub(crate) enum NotTaken {
    /// The vault the way named is not open any more.
    Closed,
    /// The vault is open to read only.
    ReadOnly,
    /// A stick is in the way: no form takes a secret.
    StickIn,
    /// A page over the vault's contents holds what a person typed or began.
    Over(Over),
    /// The put's own refusal, or a lock sealing the vault.
    Unsaved(Unsaved),
    /// The text holds no entry.
    NoEntry,
}

/// A page that stands over the vault's contents, in use.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) enum Over {
    Unlock,
    NewVault,
    Gpg,
    Form,
}

impl Worded for NotTaken {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            NotTaken::Closed => Line::Fixed(EN.vault_no_vault_is_open),
            NotTaken::ReadOnly => Line::Fixed(EN.vault_error_read_only),
            NotTaken::StickIn => Line::Fixed(EN.read_need_no_stick),
            NotTaken::Over(Over::Unlock) => Line::Fixed(EN.vaults_unlock_in_use),
            NotTaken::Over(Over::NewVault) => Line::Fixed(EN.vaults_create_in_use),
            NotTaken::Over(Over::Gpg) => Line::Fixed(EN.vaults_gpg_in_use),
            NotTaken::Over(Over::Form) => Line::Fixed(EN.vaults_form_in_use),
            NotTaken::Unsaved(why) => why.words(show),
            NotTaken::NoEntry => Line::Fixed(EN.vaults_not_a_totp_setup),
        }
    }
}

/// The code goes into the vault the way named: at once where it is open, else once its Unlock,
/// opened here, ends with it open. The scan that asked is told by its ticket whether it was taken;
/// where it was not, nothing here changed and a note says why.
pub(crate) fn asked(
    state: &mut State,
    ticket: Ticket,
    text: SecretText,
    to: SetupInto,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let done = match to {
        SetupInto::Open(id) => into(state, id, text, cx),
        SetupInto::Locked(file, name) => match state.open.opened_from(file).map(|o| o.id) {
            Some(id) => into(state, id, text, cx),
            None => carry(state, file, name, &text, cx),
        },
    };
    match done {
        Ok(fx) => fx.out(Out::SetupAnswered(ticket, SetupAnswer::Taken)),
        Err(why) => Effects::none()
            .note(why)
            .out(Out::SetupAnswered(ticket, SetupAnswer::Refused)),
    }
}

/// The code waits on `file`'s Unlock, which comes up; one already up on it keeps what is typed.
fn carry(
    state: &mut State,
    file: FileId,
    name: Text,
    text: &SecretText,
    cx: &Ctx<'_>,
) -> Result<Effects<Msg, Out>, NotTaken> {
    let up = state.unlock.picked().is_some_and(|p| p.file == file);
    // What stands over the contents would hide them once the vault is open.
    if let Some(over) = over(state, up) {
        return Err(NotTaken::Over(over));
    }
    let fx = if up {
        Effects::none()
    } else {
        open_file(state, file, name, cx)
    };
    // Unlock takes no pick while a try is under way: the code never waits on another file.
    if state.unlock.picked().is_none_or(|p| p.file != file) {
        return Err(NotTaken::Over(Over::Unlock));
    }
    state.setup = Carried::new(file, text);
    Ok(fx)
}

/// The page in use that stands over the vault's contents or takes their place, in the order
/// `present` shows them (`mine`: Unlock is up on the very file, and stays).
fn over(state: &State, mine: bool) -> Option<Over> {
    if !mine && state.unlock.in_use() {
        Some(Over::Unlock)
    } else if state.list.inner().creating() {
        Some(Over::NewVault)
    } else if state.gpg.in_use() {
        Some(Over::Gpg)
    } else if state.contents.form_in_use() {
        Some(Over::Form)
    } else {
        None
    }
}

/// Costs a parse of the entries and the count of the vault's room. The vault's contents are shown;
/// a setup code opens a new entry's form, filled, which its Save adds; entries are added at once,
/// and said.
///
/// # Errors
/// Why the vault takes none of it: nothing here changed.
pub(crate) fn into(
    state: &mut State,
    id: VaultId,
    text: SecretText,
    cx: &Ctx<'_>,
) -> Result<Effects<Msg, Out>, NotTaken> {
    use faraday_vault_contents::{Msg as C, Press as P};
    let text = SecretText::of(text.as_str().trim());
    writable(state, id)?;
    if crate::stick::is_in(&cx.view) {
        return Err(NotTaken::StickIn);
    }
    if let Some(over) = over(state, false) {
        return Err(NotTaken::Over(over));
    }
    let entries = if entries::otpauth_names(text.as_str()).is_some() {
        None
    } else {
        Some(fitting(state, id, &text, cx)?)
    };
    let shown = put_away(state, cx);
    // The Load sheet an unlock offers gives way to the code (`main`'s `read_carried_land`): the
    // vault's contents offer it again.
    let shown = [C::Show(id), C::Press(P::LoadNotNow)]
        .into_iter()
        .fold(shown, |fx, m| {
            fx.and(Vaults::update(state, Msg::Contents(m), cx))
        });
    Ok(match entries {
        Some(entries) => shown.and(put_all(state, id, entries, cx)),
        None => [C::Press(P::AddKind(ENTRIES)), C::Setup(text)]
            .into_iter()
            .fold(shown, |fx, m| {
                fx.and(Vaults::update(state, Msg::Contents(m), cx))
            }),
    })
}

/// The pages over the contents that hold nothing a person gave them ([`over`]) go: an Unlock with
/// nothing typed, the codes screen, the GPG page.
fn put_away(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let mut fx = Effects::none();
    if state.unlock.picked().is_some() {
        // The page that asked for that unlock is not gone back to: the code's vault is shown.
        state.unlock_back = false;
        let back = faraday_vault_unlock::Press::Back;
        fx = fx.and(Vaults::update(state, Msg::Unlock(back.into()), cx));
    }
    if state.totp.is_up() {
        let back = faraday_totp::Press::Back;
        fx = fx.and(Vaults::update(state, Msg::Totp(back.into()), cx));
    }
    if state.gpg.is_up() {
        let back = faraday_gpg::Press::Back;
        fx = fx.and(Vaults::update(state, Msg::Gpg(back.into()), cx));
    }
    fx
}

/// Whether open vault `id` can be written to now.
fn writable(state: &State, id: VaultId) -> Result<(), NotTaken> {
    if !state.open.each().iter().any(|o| o.id == id) {
        Err(NotTaken::Closed)
    } else if state.seal.sealing() {
        Err(NotTaken::Unsaved(Unsaved::Sealing))
    } else if state.open.store.read_only(id).is_some() {
        Err(NotTaken::ReadOnly)
    } else {
        Ok(())
    }
}

/// The entries of `text`, where open vault `id` has room for every one of them (`main`'s
/// `no_room`): never some of them.
fn fitting(
    state: &State,
    id: VaultId,
    text: &SecretText,
    cx: &Ctx<'_>,
) -> Result<Vec<Record>, NotTaken> {
    let entries = entries::parse(text.as_str());
    if entries.is_empty() {
        return Err(NotTaken::NoEntry);
    }
    let all: Vec<&Record> = entries.iter().collect();
    let why = match state.open.store.fit(cx.compute, id, &[], &all) {
        Room::Fits => return Ok(entries),
        Room::Full => PutRefusal::NoRoom,
        Room::Short(n) => PutRefusal::Short(vaults::short_need_mib(&state.open.store, id, n)),
    };
    Err(NotTaken::Unsaved(Unsaved::Put(why)))
}

/// Costs a parse of the entries and the count of the vault's room. Every entry in `text` is added
/// to open vault `id`, and how many is said; where they do not all fit none is, and that is said.
pub(crate) fn add_entries(
    state: &mut State,
    id: VaultId,
    text: &SecretText,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    match writable(state, id).and_then(|()| fitting(state, id, text, cx)) {
        Ok(entries) => put_all(state, id, entries, cx),
        Err(why) => Effects::none().note(why),
    }
}

/// The entries, for which the vault has room, put in it, and how many said.
fn put_all(
    state: &mut State,
    id: VaultId,
    entries: Vec<Record>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let n = entries.len();
    for record in entries {
        // The vault is open, writable and has room for them all, and an entry is of no set to ask
        // about: a put's refusal here is a bug, said and not hidden.
        if let Err(why) = put_staged(state, Some(id), Staged::Made(record), false, cx) {
            return put_told(state, Some(id), cx).note(Unsaved::Put(why));
        }
    }
    put_told(state, Some(id), cx).note(Added(n))
}
