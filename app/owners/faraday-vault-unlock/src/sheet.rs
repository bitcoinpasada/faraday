//! **Open this copy?**, the dialog an unlock of an older copy stops at (VAULT §11): the vault named,
//! the line that says why, and **Keep locked** and **Open**. It is never refused; Keep locked,
//! Escape, Back and a press beside it close the copy unread.

use faraday_kernel::{Show, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, Shown, Style};
use faraday_port::values::Anchor;
use faraday_present::offer;
use faraday_strings::Strings;
use faraday_text::Text;

use crate::state::Older;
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

/// `count` seals in words: "once", "12 times".
fn times(count: u64, s: &Strings) -> Text {
    if count == 1 {
        Text::of(s.vault_once)
    } else {
        Text::fill(s.vault_times, &[&count.to_string()]) // public text: a seal count
    }
}

/// Why the copy is asked about: older than one seen, or another copy of the same count.
pub(crate) fn older_line(older: Older, s: &Strings) -> Text {
    if older.mine < older.seen {
        Text::fill(
            s.vault_seals_older,
            &[times(older.mine, s).as_str(), times(older.seen, s).as_str()],
        )
    } else {
        Text::fill(s.vault_seals_same_count, &[times(older.mine, s).as_str()])
    }
}

/// The dialog while a copy is held, with its anchor.
pub fn sheet<'s>(
    state: &'s State,
    view: &View<'s>,
    show: &Show<'s>,
) -> Option<(Anchor, DialogModel<'s, Press>)> {
    let older = state.older?;
    let s = show.strings();
    let name = state
        .pick
        .as_ref()
        .map(|p| p.name.clone())
        .unwrap_or_default();
    let button = |label: &'static str, style: Style, press: Press| ButtonModel {
        label: Shown::plain(label),
        style,
        offered: offer::<Press, VaultUnlock>(state, &Msg::Press(press.clone()), press, view),
        chosen: false,
        icon: None,
    };
    let body = vec![
        Block::Headline(Shown::plain(s.vault_older_head)),
        Block::Heading(Shown::made(name)),
        Block::Heading(Shown::made(older_line(older, s))),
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
