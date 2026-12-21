//! **Open this copy?**, the dialog an unlock of an older copy stops at (VAULT §11): the vault named,
//! the line that says why, and **Keep locked** and **Open**. It is never refused; Keep locked,
//! Escape, Back and a press beside it close the copy unread.

use faraday_kernel::{Show, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, Shown, Style};
use faraday_port::values::Anchor;
use faraday_present::offer;
use faraday_present::vault_words::older_copy;

use crate::{Msg, Press, State, VaultUnlock};

/// **Open this copy?**.
pub const OLDER_SHEET: Anchor = Anchor {
    scope: "vault_unlock.Older",
    n: 2,
};

/// Where the dialog's scroll stands.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "vault_unlock.Older",
    n: 3,
};

/// The dialog while a copy is held, with its anchor.
pub fn sheet<'s>(
    state: &'s State,
    view: &View<'s>,
    show: &Show<'s>,
) -> Option<(Anchor, DialogModel<'s, Press>)> {
    let older = state.older.as_ref()?;
    let s = show.strings();
    let name = state
        .pick
        .as_ref()
        .map(|p| p.name.clone())
        .unwrap_or_default();
    let button = |label: &'static str, style: Style, press: Press| {
        ButtonModel::new(
            Shown::plain(label),
            style,
            offer::<Press, VaultUnlock>(state, &Msg::Press(press.clone()), press, view),
        )
    };
    let body = vec![
        Block::Headline(Shown::plain(s.vault_older_head)),
        Block::Heading(Shown::made(name)),
        Block::Heading(Shown::made(older_copy(
            older.mine,
            older.seen,
            older.from.as_ref(),
            s,
        ))),
    ];
    let foot = vec![
        button(s.vault_older_back, Style::Text, Press::OlderKeep),
        button(s.vault_older_open, Style::Filled, Press::OlderOpen),
    ];
    Some((
        OLDER_SHEET,
        DialogModel {
            sheet: SheetModel {
                head: None,
                body: Content(body),
                foot: ButtonsModel::row(foot),
                beside: Some(Press::OlderKeep),
                close: faraday_organisms::Close::Press(Press::OlderKeep),
                scroll: SCROLL,
            },
            want: 0.0,
        },
    ))
}
