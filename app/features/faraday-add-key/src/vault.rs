//! Check a signer's way to a seed the vaults keep (`main`'s seed sheet's **Open a vault**,
//! `signer_seed_from_vault`; drawn as Spend's sign step draws its vault ways): the seed an open
//! vault keeps loads from it, a locked vault held in Files is unlocked and the person comes back
//! here, and with no vault file held the vaults' list opens.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{LoadVaultKey, VaultKeyRefusal};
use faraday_kernel::{Ctx, Effects, FileId, Line, Public, Show, Ticket, View, Worded};
use faraday_organisms::content::Block;
use faraday_organisms::{ButtonModel, Shown, Style};
use faraday_present::vault_keys::{locked, row_of};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::msg::Added;
use crate::state::{Back, State};
use crate::{Msg, Out, Press};

/// What Load from vault says once the session answers.
#[derive(Public)]
pub(crate) enum Said {
    /// The key of this fingerprint was loaded from the vault of this name.
    Loaded(Fingerprint, Text),
    /// The self-test has not passed: a vault's keys load once it has.
    SelfTest,
    /// The record is no longer there, or is not the key of the fingerprint asked for.
    Gone,
    /// The keys refused it.
    Keys(faraday_keys::Refusal),
}

impl Worded for Said {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Said::Loaded(fp, vault) => Line::Filled(Text::fill(
                s.vaults_loaded_note,
                &[faraday_organisms::fp_text(fp.0).as_str(), vault.as_str()],
            )),
            Said::SelfTest => Line::Fixed(s.vault_load_after_selftest),
            Said::Gone => Line::Fixed(s.convert_vault_key_gone),
            Said::Keys(why) => Line::Filled(faraday_present::refused::refusal_words(s, why)),
        }
    }
}

/// The seed Check a signer asks for: the fingerprint of a key that signed, where Add a key was
/// begun for one.
fn wanted(state: &State) -> Option<Fingerprint> {
    state
        .begun
        .wanted
        .filter(|_| state.begun.back == Back::SignerCheck)
}

/// The vaults' ways to the seed Check a signer asks for, each a tonal button as the page's gate
/// offers it: **Load from vault** where an open vault keeps it, **Open {vault}** for each vault
/// file held that is locked, and **Open a vault** where no vault file is held. None for any other
/// begin, or where there is no way.
pub(crate) fn ways<'s>(
    state: &State,
    view: &View<'_>,
    s: &'static Strings,
    button: impl Fn(Shown<'s>, Style, Press) -> ButtonModel<'s, Press>,
) -> Option<Block<'s, Press>> {
    let fp = wanted(state)?;
    let mut buttons = Vec::new();
    if row_of(view, fp).is_some() {
        buttons.push(button(
            Shown::plain(s.step_load_from_vault),
            Style::Tonal,
            Press::LoadFromVault(fp),
        ));
    }
    let (any, closed) = locked(view);
    buttons.extend(closed.into_iter().map(|v| {
        button(
            Shown::made(Text::fill(s.step_open_vault, &[v.name.as_str()])),
            Style::Tonal,
            Press::Unlock(v.file),
        )
    }));
    if !any {
        buttons.push(button(
            Shown::plain(s.signer_open_a_vault),
            Style::Tonal,
            Press::OpenVaults,
        ));
    }
    (!buttons.is_empty()).then_some(Block::Buttons(buttons))
}

/// Load from vault: the session loads the seed of this fingerprint from the open vault that keeps
/// it, and checks that the key it loads is of that fingerprint. Only the seed asked for.
pub(crate) fn load(state: &mut State, fp: Fingerprint, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(row) = row_of(&cx.view, fp).filter(|_| wanted(state) == Some(fp)) else {
        return Effects::none().note(Said::Gone);
    };
    let change = LoadVaultKey {
        vault: row.vault,
        record: row.record,
        fingerprint: row.fingerprint,
        wallet: None,
    };
    let ticket = state.from_vault.begin();
    let asked = (ticket, row.vault_name);
    Effects::none().change(change, asked, |(ticket, vault), done| Msg::VaultKey {
        ticket,
        vault,
        done,
    })
}

/// **Open {vault}**: the vault of this file is asked for, while it is still held and locked.
pub(crate) fn unlock(state: &State, file: FileId, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match locked(&cx.view).1.into_iter().find(|v| v.file == file) {
        Some(v) if wanted(state).is_some() => Effects::none().out(Out::Unlock(v.file, v.name)),
        _ => Effects::none(),
    }
}

/// **Open a vault**: the vaults' list, while no vault file is held.
pub(crate) fn open_vaults(state: &State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if wanted(state).is_none() || locked(&cx.view).0 {
        return Effects::none();
    }
    Effects::none().out(Out::Vaults)
}

/// The session's answer: the seed loaded ends Add a key as a seed typed does, back to the Result;
/// else why not. A moving session and a lock say so themselves. An answer that comes once the page
/// was left or begun for something else is no one's.
pub(crate) fn loaded(
    state: &mut State,
    ticket: Ticket,
    vault: Text,
    done: Result<Fingerprint, VaultKeyRefusal>,
) -> Effects<Msg, Out> {
    if !state.from_vault.take(ticket) {
        return Effects::none();
    }
    let said = match done {
        Ok(fingerprint) => {
            let begun = state.begun.clone();
            state.reset(begun);
            return Effects::none()
                .note(Said::Loaded(fingerprint, vault))
                .out(Out::Added(Added {
                    fingerprint,
                    key: None,
                }));
        }
        Err(VaultKeyRefusal::Moving | VaultKeyRefusal::Stopped) => return Effects::none(),
        Err(VaultKeyRefusal::SelfTest) => Said::SelfTest,
        Err(VaultKeyRefusal::Gone) => Said::Gone,
        Err(VaultKeyRefusal::Keys(why)) => Said::Keys(why),
    };
    Effects::none().note(said)
}
