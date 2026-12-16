//! Tools' GPG key tile with no vault open and no key's flow waiting asks first (`docs/GPG-PAPERKEY.md`
//! §4.1, `main`'s `Sheet::GpgTile`): a dialog over the page with a row for **Make a key**, one for
//! **Restore from a paperkey** and **Cancel**. Make begins the backup flow of GPG keys; Restore
//! shows the vault pages, whose owner opens the Restore a GPG key sheet.

use faraday_kernel::{Effects, Top, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, Offered, RowModel, Shown, Style};
use faraday_port::values::Anchor;
use faraday_present::Pressed;
use faraday_strings::EN;

use crate::{Msg, Out, Press, State};

/// What a press on the question sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum GpgAskPress {
    /// Make a key: the backup flow of GPG keys begins.
    Make,
    /// Restore from a paperkey: the vault pages show the Restore a GPG key sheet.
    Restore,
    /// Put the question away.
    Cancel,
}

pub(crate) const SCROLL: Anchor = Anchor {
    scope: "device.GpgAsk",
    n: 0,
};

fn offered(press: GpgAskPress) -> Offered<Press> {
    Offered::Yes(Press::GpgAsk(press))
}

/// The question, while it is up.
pub(crate) fn sheet<'s>(
    state: &State,
    view: &View<'_>,
) -> Option<(Anchor, DialogModel<'s, Press>)> {
    if !state.gpg_ask {
        return None;
    }
    let row = |label, offered| RowModel::opens(Shown::plain(label), Shown::plain(""), offered);
    // Restore is dimmed in Practice, as Make is (`docs/DEMO.md` §4): it takes no press there.
    let restore = if view.mode.practice {
        Offered::No
    } else {
        offered(GpgAskPress::Restore)
    };
    let body = vec![
        Block::Headline(Shown::plain(EN.catalog_gpg_key)),
        Block::Rows(vec![
            row(EN.vault_make_a_key, offered(GpgAskPress::Make)),
            row(EN.gpg_restore_action, restore),
        ]),
    ];
    let cancel = ButtonModel::new(
        Shown::plain(EN.vault_cancel),
        Style::Text,
        offered(GpgAskPress::Cancel),
    );
    Some((
        SCROLL,
        DialogModel {
            sheet: SheetModel {
                head: None,
                body: Content(body),
                foot: ButtonsModel::row(vec![cancel]),
                beside: Some(Press::GpgAsk(GpgAskPress::Cancel)),
                close: faraday_organisms::Close::Press(Press::GpgAsk(GpgAskPress::Cancel)),
                scroll: SCROLL,
            },
            want: 1000.0,
        },
    ))
}

/// A press on the question: it goes, and Make or Restore does what it says.
pub(crate) fn update(press: GpgAskPress, state: &mut State) -> Effects<Msg, Out> {
    if !state.gpg_ask {
        return Effects::none();
    }
    state.gpg_ask = false;
    match press {
        GpgAskPress::Cancel => Effects::none(),
        GpgAskPress::Make => {
            Effects::none().then(Msg::Wallets(faraday_wallets_area::Msg::back_up_gpg()))
        }
        GpgAskPress::Restore => Effects::none().out(Out::Top(Top::RestoreGpg)),
    }
}
