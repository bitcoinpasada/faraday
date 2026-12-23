use faraday_kernel::{Show, View};
use faraday_organisms::Shown;
use faraday_organisms::content::Block;
use faraday_organisms::nav::BackLink;
use faraday_port::values::Anchor;
use faraday_present::aids::{Aids, Hands};
use faraday_present::{Present, way_back as way_back_to};

use crate::{Model, Press, SheetModel, State, Vaults};

impl<'s> Hands<'s, Press> for Model<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Model::List(model) => {
                <faraday_vault_list::VaultList as Present>::aids(model, view, show)
                    .lifted(Press::List)
            }
            Model::Unlock(model) => {
                <faraday_vault_unlock::VaultUnlock as Present>::aids(model, view, show)
                    .lifted(Press::Unlock)
            }
            Model::Contents(model) => {
                <faraday_vault_contents::VaultContents as Present>::aids(model, view, show)
                    .lifted(Press::Contents)
            }
            Model::Codes(model) => {
                <faraday_totp::Totp as Present>::aids(model, view, show).lifted(Press::Totp)
            }
            Model::Gpg(model) => {
                <faraday_gpg::Gpg as Present>::aids(model, view, show).lifted(Press::Gpg)
            }
        }
    }
}

impl<'s> Hands<'s, Press> for SheetModel<'s> {
    fn aids(&self, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            // The contents' and the GPG page's sheets are dialogs, which offer no aid.
            SheetModel::Contents(dialog) => Aids::of_no_page(dialog),
            SheetModel::Gpg(dialog) => Aids::of_no_page(dialog),
            SheetModel::Unlock(dialog) => Aids::of_no_page(dialog),
            SheetModel::List(dialog) => Aids::of_no_page(dialog),
        }
    }
}

impl Present for Vaults {
    type Model<'s> = Model<'s>;

    fn aids<'s>(model: &Model<'s>, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        model.aids(view, show)
    }

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        // Unlock's page shows while a vault is picked: it ends when the person leaves it.
        if state.unlock.picked().is_some() {
            return Model::Unlock(faraday_vault_unlock::VaultUnlock::present(
                &state.unlock,
                view,
                show,
            ));
        }
        // Make a new vault stands over the page it was begun from: an item's page that waits
        // for the vault included (VAULT §7.2).
        if state.list.inner().creating() {
            return Model::List(
                faraday_vault_list::VaultList::present(&state.list, view, show)
                    .with_dice(dice(state, view)),
            );
        }
        // The codes screen is over the contents page under it.
        if state.totp.is_up() {
            return Model::Codes(faraday_totp::Totp::present(&state.totp, view, show));
        }
        // A GPG key of an open vault is shown in place of its item's page, and a restore of one
        // in place of the contents; the sheet a restore begins from is over the contents
        // (`sheets`).
        if state.contents.is_up() && state.gpg.is_up() {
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
        // The list, its pane's rows marked with what the one open vault holds.
        Model::List(
            faraday_vault_list::VaultList::present(&state.list, view, show).with_marks(
                &state.marks,
                &state.list,
                view,
                show,
            ),
        )
    }
}

/// Generate with dice's blocks while the entry is open on the card shown: none with a stick in,
/// which the rolls and the words they make are kept from.
fn dice<'s>(
    state: &'s State,
    view: &View<'_>,
) -> Vec<Block<'s, faraday_present::PressOf<faraday_vault_list::NewVault>>> {
    let Some(rolling) = state.list.inner().rolling() else {
        return Vec::new();
    };
    if crate::stick::is_in(view) {
        return Vec::new();
    }
    let (entry, part) = state.dice.entry();
    faraday_randomness::dice_entry_blocks(
        entry,
        part.filter(|_| rolling.focused),
        &faraday_randomness::Ask {
            wrap: faraday_vault_list::Rolling::press,
            on_rolls: rolling.on_rolls(),
            keys: |t| faraday_vault_list::Rolling::press(faraday_randomness::Pad::Key(t)),
            roller: state.dice.roller_offered(view),
            cost_bits: rolling.cost_bits,
        },
    )
}

/// The flows in progress under Vaults, for the navigation's second badge: Create a vault while
/// its form stands, wherever it was begun from.
#[must_use]
pub fn flows_in_progress(state: &State) -> usize {
    usize::from(state.list.begun())
}

/// Whether the list of vault files is the page `state` shows (not Unlock, Make a new vault, the
/// codes screen, a GPG key or a vault's contents): the one search has its place there.
#[must_use]
pub fn on_list(state: &State) -> bool {
    state.unlock.picked().is_none()
        && !state.list.inner().creating()
        && !state.totp.is_up()
        && !state.contents.is_up()
}

/// Whether a sheet of the vaults is up over the page that asked for it, whosever it is, and takes
/// its keys: the seeds kept with no passphrase (`Top::VaultSeeds`), a Load sheet asked for there,
/// and **Open this copy?** of a vault the import or a backup flow unlocks.
#[must_use]
pub fn seeds_asked(state: &State) -> bool {
    state.contents.seeds_asked() || state.unlock.asks_over_a_page()
}

/// The way back of the vault page shown, for the top app bar (DESIGN §4.1), in the order
/// `present` picks the page: Unlock's and a vault's land on the list of vaults, an item's on its
/// vault, and the codes screen's and a GPG key's on the vault they were opened from, each named
/// after where it lands. The list is the destination's top page and has none.
pub fn way_back<'s>(
    state: &State,
    view: &View<'s>,
    show: &Show<'_>,
) -> Option<BackLink<'s, Press>> {
    let vaults = || Shown::plain(show.strings().compact_vaults);
    let to_vault = || {
        faraday_vault_contents::shown_vault_name(&state.contents, view)
            .map_or_else(vaults, Shown::made)
    };
    if state.unlock.picked().is_some() {
        return Some(way_back_to(
            vaults(),
            Press::Unlock(faraday_vault_unlock::Press::Back),
            show,
        ));
    }
    // Make a new vault is a step flow: its bar's way back is the flow's own.
    if state.list.inner().creating() {
        return None;
    }
    if state.totp.is_up() {
        return Some(way_back_to(
            to_vault(),
            Press::Totp(faraday_totp::Press::Back),
            show,
        ));
    }
    if state.contents.is_up() && state.gpg.is_up() {
        return Some(way_back_to(
            to_vault(),
            Press::Gpg(faraday_gpg::Press::Back),
            show,
        ));
    }
    if state.contents.is_up() {
        return faraday_vault_contents::way_back(&state.contents, view, show)
            .map(|back| back.map(Press::Contents));
    }
    None
}

/// The vault area's sheets on show, each with its anchor, the lowest first (06 §4.2): the
/// contents' Load sheet and sheet of seeds kept with no passphrase, and over them the GPG page's
/// **Restore a GPG key**, opened from the contents, Unlock's **Open this copy?** and Make a new vault's
/// **Add a key file**. Lock's comes with its own.
pub fn sheets<'s>(
    state: &'s State,
    view: &View<'s>,
    show: &Show<'s>,
) -> Vec<(Anchor, SheetModel<'s>)> {
    let contents = faraday_vault_contents::sheet(&state.contents, view, show)
        .map(|(anchor, dialog)| (anchor, SheetModel::Contents(dialog)));
    let gpg = state
        .contents
        .is_up()
        .then(|| faraday_gpg::sheet(&state.gpg, view, show))
        .flatten()
        .map(|(anchor, dialog)| (anchor, SheetModel::Gpg(dialog)));
    let older = faraday_vault_unlock::sheet(&state.unlock, view, show)
        .map(|(anchor, dialog)| (anchor, SheetModel::Unlock(dialog)));
    let key = faraday_vault_list::sheet(&state.list, view, show)
        .map(|(anchor, dialog)| (anchor, SheetModel::List(dialog)));
    contents
        .into_iter()
        .chain(gpg)
        .chain(older)
        .chain(key)
        .collect()
}
