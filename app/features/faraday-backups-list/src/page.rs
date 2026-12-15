//! The Backups page (`main`'s `backups/screen.rs`): the wallets in a list pane with the one
//! chosen beside it, or on a small panel the one chosen with Previous and Next.
//!
//! A control is drawn only where its press does something. Open the wallet, Back up, Unlock and a
//! place's row take no press here (their pages and flows are not reachable from this feature), so
//! they are drawn dimmed, with no press (the spec's Open line says so).

use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, Offered, Paint, Role, RowModel, Shown, Style, Ui,
};
use faraday_plan::Tag;
use faraday_templates::menu_page::{draw_beside_by, draw_content};
use faraday_text::text;

use crate::entries::Entry;
use crate::lines::{Line, Tone};
use crate::model::Words;
use crate::{BackupsList, Model, Press, SCROLL, Ways};

/// A line's state colour.
fn tone(t: Tone) -> Paint {
    match t {
        Tone::Ok => Role::Ok.paint(),
        Tone::Warn => Role::Warning.paint(),
        Tone::Err => Role::Error.paint(),
        Tone::Dim => Role::OnSurfaceVariant.paint(),
    }
}

/// A button that takes no press.
fn dimmed<'s>(label: Shown<'s>, style: Style) -> ButtonModel<'s, Press> {
    ButtonModel {
        label,
        style,
        offered: Offered::No,
        chosen: false,
        icon: None,
    }
}

fn button<'s>(label: Shown<'s>, style: Style, press: Press) -> ButtonModel<'s, Press> {
    ButtonModel {
        label,
        style,
        offered: Offered::Yes(press),
        chosen: false,
        icon: None,
    }
}

/// One place of a map: where, what it holds and its tag, and what was seen of it.
fn place_row(l: &Line) -> RowModel<'_, Press> {
    let holds = match l.tag {
        Some(t) if !l.holds.is_empty() && l.public_too => text!(
            "{} · {}, {}",
            l.holds.as_str(),
            t.name(),
            Tag::Public.name()
        ),
        Some(t) if !l.holds.is_empty() => text!("{} · {}", l.holds.as_str(), t.name()),
        _ => l.holds.clone(),
    };
    RowModel {
        headline: Shown::plain(&l.place),
        supporting: Shown::made(holds),
        trailing: Some((Shown::plain(&l.state), tone(l.tone))),
        offered: Offered::No,
        chosen: false,
        whole: false,
        chevron: false,
    }
}

/// The wallet shown: its name and shape, its places or that it has no plan, and its buttons.
fn detail<'a>(
    e: &'a Entry,
    w: &'a Words,
    turn: Option<(usize, usize)>,
    back: bool,
) -> Content<'a, Press> {
    let mut blocks = Vec::new();
    // Beside the session pane the detail stands in the list's place: its way back is here.
    if back {
        blocks.push(Block::Buttons(vec![button(
            Shown::plain(w.back),
            Style::Text,
            Press::Close,
        )]));
    }
    blocks.push(Block::Heading(Shown::plain(&e.name)));
    if !e.shape.is_empty() {
        blocks.push(Block::Fact {
            label: Shown::plain(w.wallet),
            value: Shown::plain(&e.shape),
            mono: false,
        });
    }
    match &e.lines {
        Some(lines) => blocks.push(Block::Rows(lines.iter().map(place_row).collect())),
        // What is not backed up is a warning (`main` drew it in the warning role).
        None => blocks.push(Block::Caution(CautionModel {
            text: Shown::plain(w.no_plan),
            size: CautionSize::Label,
        })),
    }
    let mut buttons = Vec::new();
    if e.wallet.is_some() {
        buttons.push(dimmed(Shown::plain(w.open_wallet), Style::Outlined));
        buttons.push(dimmed(Shown::plain(w.back_up), Style::Outlined));
    }
    if let Some(label) = &w.unlock {
        buttons.push(dimmed(Shown::plain(label), Style::Filled));
    }
    if !buttons.is_empty() {
        blocks.push(Block::Buttons(buttons));
    }
    if let Some((n, at)) = turn {
        blocks.extend(pages(w, n, at));
    }
    Content(blocks)
}

/// With no wallet known: Make a new wallet and Restore.
fn none_known<'a>(w: &'a Words, ways: Ways) -> Content<'a, Press> {
    // Each only where the page it opens is built; otherwise it is drawn dimmed.
    let way = |label, style, built, press| {
        if built {
            button(Shown::plain(label), style, press)
        } else {
            dimmed(Shown::plain(label), style)
        }
    };
    Content(vec![Block::Empty(EmptyModel {
        line: Shown::plain(w.no_wallet),
        ways: vec![
            way(w.make, Style::Filled, ways.make, Press::Make),
            way(w.restore, Style::Outlined, ways.restore, Press::Restore),
        ],
    })])
}

/// The wallets, one row each, the shown one chosen.
fn list(entries: &[Entry], at: usize) -> Content<'_, Press> {
    Content(vec![Block::Rows(
        entries
            .iter()
            .enumerate()
            .map(|(k, e)| RowModel {
                headline: Shown::plain(&e.name),
                supporting: Shown::plain(&e.shape),
                trailing: None,
                offered: Offered::Yes(Press::Choose(k)),
                chosen: k == at,
                whole: false,
                chevron: false,
            })
            .collect(),
    )])
}

/// The small panel's turning, as blocks under the wallet shown: which wallet, Previous and Next,
/// dimmed at the ends.
fn pages(w: &Words, n: usize, at: usize) -> Vec<Block<'_, Press>> {
    let turn = |label: &'static str, to: Option<usize>| match to {
        Some(k) => button(Shown::plain(label), Style::Outlined, Press::Choose(k)),
        None => dimmed(Shown::plain(label), Style::Outlined),
    };
    vec![
        Block::Fact {
            label: Shown::plain(w.wallet),
            value: Shown::plain(&w.count),
            mono: false,
        },
        Block::Buttons(vec![
            turn(w.previous, at.checked_sub(1)),
            turn(w.next, (at + 1 < n).then_some(at + 1)),
        ]),
    ]
}

impl faraday_present::Page for BackupsList {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        let Some(e) = model.entries.get(model.at) else {
            draw_content(&none_known(&model.words, model.ways), ui, SCROLL);
            return;
        };
        // Beside the session pane the menu pane holds the list or, once one is chosen, its
        // detail, which Back and Escape put away; on one column the detail is turned with
        // Previous and Next.
        let close = model.open.then(|| {
            (
                Press::Close,
                (
                    Shown::made(model.words.back_name.clone()),
                    Shown::made(model.words.back_phrase.clone()),
                ),
            )
        });
        let tile = if model.open {
            detail(e, &model.words, None, true)
        } else {
            list(&model.entries, model.at)
        };
        let turn = (model.entries.len() > 1).then_some((model.entries.len(), model.at));
        let one = detail(e, &model.words, turn, false);
        draw_beside_by(
            &model.panes,
            model.session.as_ref(),
            (&tile, close),
            &one,
            ui,
            SCROLL,
        );
    }
}
