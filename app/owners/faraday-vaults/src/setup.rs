//! A TOTP setup code or vault entries a scan read on another page, put in a vault by the read
//! card's way over (`docs/SCANNING.md` §5.3; `main`'s `vault_scanned_entry`): in the open vault it
//! named at once, or in the vault on a file once that is unlocked (`main`'s `read_carried_land`).
//! The code carried lives only while that file's Unlock is on show.

use faraday_kernel::feature::SetupInto;
use faraday_kernel::{AtLock, Ctx, Effects, Feature, FileId, Line, Public, Show, Worded};
use faraday_keys::vault::{Staged, VaultId};
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::entries;

use crate::save::Unsaved;
use crate::update::{ENTRIES, form_refused, open_file, put_staged, put_told};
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

/// What the scan's entries did in the vault, said.
#[derive(Public)]
pub(crate) enum Entered {
    /// This many entries were added.
    Added(usize),
    /// The text holds no entry.
    None,
}

impl Worded for Entered {
    fn words(&self, _show: &Show<'_>) -> Line {
        match self {
            Entered::Added(n) => Line::Filled(Text::fill(
                EN.vaults_added,
                &[
                    &Text::num(*n as u64),
                    if *n == 1 {
                        EN.vaults_entry_inline
                    } else {
                        EN.vaults_entries_inline
                    },
                ],
            )),
            Entered::None => Line::Fixed(EN.vaults_not_a_totp_setup),
        }
    }
}

/// The code goes into the vault the way named: at once where it is open, else once its Unlock,
/// opened here, ends with it open.
pub(crate) fn asked(
    state: &mut State,
    text: SecretText,
    to: SetupInto,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    match to {
        SetupInto::Open(id) if state.open.each().iter().any(|o| o.id == id) => {
            into(state, id, text, cx)
        }
        // quiet: the vault closed between the card's drawing and its press, by a lock, which
        // drops the card too.
        SetupInto::Open(_) => Effects::none(),
        SetupInto::Locked(file, name) => match state.open.opened_from(file).map(|o| o.id) {
            Some(id) => into(state, id, text, cx),
            None => {
                let fx = open_file(state, file, name, cx);
                // Kept only where Unlock came up on the file.
                if state.unlock.picked().is_some() {
                    state.setup = Carried::new(file, &text);
                }
                fx
            }
        },
    }
}

/// Costs a parse of the entries. The vault's contents are shown; a setup code opens a new entry's
/// form, filled, which its Save adds; entries are added at once, and said.
pub(crate) fn into(
    state: &mut State,
    id: VaultId,
    text: SecretText,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    use faraday_vault_contents::{Msg as C, Press as P};
    // The Load sheet an unlock offers gives way to the code (`main`'s `read_carried_land`): the
    // vault's contents offer it again.
    let shown = [C::Show(id), C::Press(P::LoadNotNow)]
        .into_iter()
        .fold(Effects::none(), |fx, m| {
            fx.and(Vaults::update(state, Msg::Contents(m), cx))
        });
    let text = SecretText::of(text.as_str().trim());
    if entries::otpauth_names(text.as_str()).is_some() {
        if form_refused(state, cx) {
            return shown.note(refused(state));
        }
        return [C::Press(P::AddKind(ENTRIES)), C::Setup(text)]
            .into_iter()
            .fold(shown, |fx, m| {
                fx.and(Vaults::update(state, Msg::Contents(m), cx))
            });
    }
    shown.and(add_entries(state, id, &text, cx))
}

/// Costs a parse of the entries. Every entry in `text` is added to open vault `id`, and how many is
/// said; text with none says so.
pub(crate) fn add_entries(
    state: &mut State,
    id: VaultId,
    text: &SecretText,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let mut added = 0;
    for record in entries::parse(text.as_str()) {
        match put_staged(state, Some(id), Staged::Made(record), false, cx) {
            Ok(_) => added += 1,
            Err(why) => {
                let said = if state.seal.sealing() {
                    Unsaved::Sealing
                } else {
                    Unsaved::Put(why)
                };
                let fx = if added > 0 {
                    put_told(state, Some(id), cx).note(Entered::Added(added))
                } else {
                    Effects::none()
                };
                return fx.note(said);
            }
        }
    }
    if added == 0 {
        return Effects::none().note(Entered::None);
    }
    put_told(state, Some(id), cx).note(Entered::Added(added))
}

/// Why no form opens for the code: a lock is sealing the vault, or it is open to read only.
fn refused(state: &State) -> Unsaved {
    if state.seal.sealing() {
        Unsaved::Sealing
    } else {
        Unsaved::Put(faraday_kernel::vaults::PutRefusal::Unwritable)
    }
}
