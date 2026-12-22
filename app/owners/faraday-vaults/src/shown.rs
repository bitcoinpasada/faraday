//! Which of the area's pages is up, in the order a key reaches them, and whether what is typed on
//! it may be a secret: each page declares it, as the device's pages do, so a new page is matched
//! here before it builds (SECURITY-MODEL, "A stick plugged in while a vault is open").

use faraday_organisms::{PublicField, Typing};

use crate::State;

/// The page of the area that is up.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Up {
    /// The sheet of the seeds kept with no passphrase, over the page of any owner that asked.
    Seeds,
    /// Unlock, with a vault picked.
    Unlock,
    /// Make a new vault, over the page it was begun from.
    NewVault,
    /// A GPG key's restore, over the contents.
    GpgRestore,
    /// The codes screen.
    Codes,
    /// An open vault's contents.
    Contents,
    /// The list of vault files.
    List,
}

impl Up {
    /// The page `state` shows.
    pub(crate) fn of(state: &State) -> Up {
        if state.contents.seeds_asked() {
            Up::Seeds
        } else if state.unlock.picked().is_some() {
            Up::Unlock
        } else if state.list.inner().creating() {
            Up::NewVault
        } else if state.gpg.is_restoring() {
            Up::GpgRestore
        } else if state.totp.is_up() {
            Up::Codes
        } else if state.contents.is_up() {
            Up::Contents
        } else {
            Up::List
        }
    }

    /// What a key typed on the page may be.
    pub(crate) fn typing(self) -> Typing {
        match self {
            // A passphrase, a vault's entry, a key restored, a code's setup.
            Up::Seeds | Up::Unlock | Up::NewVault | Up::GpgRestore | Up::Codes | Up::Contents => {
                Typing::Private
            }
            Up::List => Typing::Public(PublicField::Search),
        }
    }
}

/// What the product's frame takes from the area: the flows in progress under Vaults
/// (`flows_in_progress`); while one of the area's pages is the page shown (`here`) or its sheet of
/// seeds is up over another's, what a key typed on it may be; whether the page shown is Make a
/// new vault opened by itself; and whether its step has a press that draws the system's
/// randomness: Make a new vault at its passphrases, whose **Create vault** draws the vault's keys,
/// and an open vault holding changes not yet sealed, whose seal draws its nonce
/// (`docs/OWN-RANDOMNESS.md` §8.1 rows 5 and 15). The frame's notice of a stick in the way stands on a page that may
/// take a secret with nothing held too.
#[must_use]
pub fn to_the_frame(state: Option<&State>, here: bool) -> (usize, Option<Typing>, bool, bool) {
    (
        state.map_or(0, crate::flows_in_progress),
        state
            .filter(|s| here || s.contents.seeds_asked())
            .map(|s| Up::of(s).typing()),
        state.is_some_and(|s| here && s.alone && s.list.inner().creating()),
        state.is_some_and(|s| here && draws_at_press(s)),
    )
}

/// Whether the step of the page up has a press that draws the system's randomness.
fn draws_at_press(state: &State) -> bool {
    match Up::of(state) {
        Up::NewVault => {
            let list = state.list.inner();
            list.form().is_some()
                && !list.busy()
                && faraday_kernel::StepFlow::at(list) == faraday_vault_list::Step::Phrases
        }
        // Not while a form, a saving panel, signing or a sheet stands over the item.
        Up::Contents => {
            !state.contents.aside()
                && !state.contents.sheet_is_up()
                && state
                    .contents
                    .current()
                    .is_some_and(|vault| state.open.changed(vault))
        }
        _ => false,
    }
}
