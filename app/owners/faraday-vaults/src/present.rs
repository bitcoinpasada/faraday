use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_port::values::Anchor;
use faraday_present::Present;

use crate::{Model, Refusal, SheetModel, State, Vaults};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        todo!()
    }
}

impl Refused for Refusal {}

impl Present for Vaults {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        // Unlock's page shows while a vault is picked: it ends when the person leaves it.
        if state.unlock.picked().is_some() {
            return Model::Unlock(faraday_vault_unlock::VaultUnlock::present(
                &state.unlock,
                view,
                show,
            ));
        }
        // The codes screen is over the contents page under it.
        if state.totp.is_up() {
            return Model::Codes(faraday_totp::Totp::present(&state.totp, view, show));
        }
        // A GPG key of an open vault is shown in place of its item's page.
        if state.contents.is_up() && state.gpg.shown().is_some() {
            return Model::Gpg(faraday_gpg::Gpg::present(&state.gpg, view, show));
        }
        // The open vault's contents, once Unlock has kept it or View contents opened it.
        if state.contents.is_up() {
            return Model::Contents(faraday_vault_contents::VaultContents::present(
                &state.contents,
                view,
                show,
            ));
        }
        Model::List(faraday_vault_list::VaultList::present(
            &state.list,
            view,
            show,
        ))
    }
}

/// The vault area's sheets on show, each with its anchor, the lowest first (06 §4.2): the
/// contents' Load sheet and sheet of seeds kept with no passphrase. Lock's and the memory dialog
/// come with theirs.
pub fn sheets<'s>(
    state: &'s State,
    view: &View<'s>,
    show: &Show<'s>,
) -> Vec<(Anchor, SheetModel<'s>)> {
    faraday_vault_contents::sheet(&state.contents, view, show)
        .map(|(anchor, dialog)| (anchor, SheetModel(dialog)))
        .into_iter()
        .collect()
}
