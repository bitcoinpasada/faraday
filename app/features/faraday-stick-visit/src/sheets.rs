//! The sheets this feature raises: Already on the stick, a vault's name taken, Write out and
//! Pull. Each is a dialog the page draws over itself.

use faraday_kernel::View;
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, Head, HeadTone, SheetModel};
use faraday_organisms::{
    ButtonModel, ButtonsModel, HoldModel, HoldTone, Icon, Offered, RowModel, Shown, Style,
};
use faraday_port::values::Anchor;
use faraday_present::offer;
use faraday_strings::Strings;
use faraday_text::Text;

use crate::present::control;
use crate::state::Sheet;
use crate::{Msg, Press, State, StickVisit, words};

/// The Overwrite hold of the name-taken sheet.
const HOLD_OVERWRITE: Anchor = Anchor {
    scope: "stick_visit.HoldOverwrite",
    n: 4,
};

fn scroll(n: u32) -> Anchor {
    Anchor {
        scope: "stick_visit.Scroll",
        n: 5 + n,
    }
}

fn button(
    state: &State,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
) -> ButtonModel<'static, Press> {
    control(state, view, Shown::plain(label), style, press, true)
}

/// The sheet on show, none when none is.
pub(crate) fn sheet(
    state: &State,
    view: &View<'_>,
    s: &'static Strings,
) -> Option<DialogModel<'static, Press>> {
    let m = view.facts.medium;
    let which = state.sheet?;
    let head = |icon: Icon, tone: HeadTone, title: Text| Head {
        icon: icon.into(),
        tone: tone.paint(),
        title: Shown::made(title),
    };
    let (title, body, foot, n) = match which {
        Sheet::Taken => {
            let rows = state
                .taken
                .iter()
                .map(|t| RowModel {
                    headline: Shown::made(Text::fill(
                        s.visit_taken_keep_both_n,
                        &[&t.name, &t.keep_as],
                    )),
                    supporting: Shown::plain(""),
                    trailing: None,
                    offered: Offered::No,
                    chosen: false,
                    whole: false,
                    chevron: false,
                })
                .collect();
            (
                head(
                    Icon::File,
                    HeadTone::Plain,
                    Text::fill(s.visit_taken_already, &[words::on_the(s, m)]),
                ),
                vec![Block::Rows(rows)],
                vec![
                    button(
                        state,
                        view,
                        s.visit_taken_cancel,
                        Style::Outlined,
                        Press::Cancel,
                    ),
                    button(
                        state,
                        view,
                        s.visit_taken_keep_both,
                        Style::Tonal,
                        Press::KeepBoth,
                    ),
                    button(
                        state,
                        view,
                        s.visit_taken_replace,
                        Style::Filled,
                        Press::Replace,
                    ),
                ],
                0,
            )
        }
        Sheet::NameTaken => {
            let t = state.names.front()?;
            let mut body = vec![Block::Heading(Shown::plain(s.vault_taken_unknown))];
            // Overwrite is offered only where the file on the stick could be read.
            if t.sha.is_some() {
                body.push(Block::Hold(HoldModel {
                    label: Shown::made(Text::fill(s.vault_taken_overwrite, &[&t.on_stick])),
                    tone: HoldTone::Error,
                    id: HOLD_OVERWRITE,
                    offered: offer::<Press, StickVisit>(
                        state,
                        &Msg::Press(Press::Overwrite),
                        Press::Overwrite,
                        view,
                    ),
                }));
            }
            let beside = ButtonModel {
                label: Shown::made(Text::fill(s.vault_taken_beside, &[&t.beside])),
                ..button(state, view, "", Style::Filled, Press::Beside)
            };
            (
                head(
                    Icon::Warning,
                    HeadTone::Warning,
                    Text::fill(s.vault_taken_title, &[&t.name, words::on_the(s, m)]),
                ),
                body,
                vec![
                    button(
                        state,
                        view,
                        s.visit_taken_cancel,
                        Style::Outlined,
                        Press::Cancel,
                    ),
                    beside,
                ],
                1,
            )
        }
        Sheet::WriteOut => {
            let then = match &state.lock_to_write {
                Some(wait) => lock_names_line(s, wait),
                None if view.facts.sticks.listed.is_empty() => {
                    Text::fill(s.write_out_lock_plug, &[words::a(s, m)])
                }
                None => Text::of(s.write_out_lock_here),
            };
            (
                head(
                    Icon::Export,
                    HeadTone::Primary,
                    Text::fill(s.write_out_target, &[words::a(s, m)]),
                ),
                vec![Block::Heading(Shown::made(then))],
                vec![
                    button(state, view, s.write_out_not_now, Style::Text, Press::Cancel),
                    button(state, view, s.write_out_lock, Style::Filled, Press::Lock),
                ],
                2,
            )
        }
        Sheet::Pull => {
            let listed = &view.facts.sticks.listed;
            let line = match listed.len() {
                0 => Text::fill(s.files_attached_unreadable, &[words::noun(s, m)]),
                1 => Text::fill(s.pull_medium_attached, &[&listed[0].label]),
                k => Text::fill(
                    s.pull_attached,
                    &[&Text::num(k as u64), words::sticks(s, m)],
                ),
            };
            (
                head(
                    Icon::Download,
                    HeadTone::Warning,
                    Text::fill(
                        s.pull_medium_to_reason,
                        &[words::noun(s, m), s.pull_default_reason],
                    ),
                ),
                vec![Block::Heading(Shown::made(line))],
                vec![button(
                    state,
                    view,
                    s.pull_cancel,
                    Style::Outlined,
                    Press::Cancel,
                )],
                3,
            )
        }
    };
    Some(DialogModel {
        sheet: SheetModel {
            head: Some(title),
            body: Content(body),
            foot: ButtonsModel::row(foot),
            beside: Some(Press::Cancel),
            close: faraday_organisms::Close::Press(Press::Cancel),
            scroll: scroll(n),
        },
        want: 0.0,
    })
}

/// The Write out sheet's line for a write waiting for the lock: its files and the stick's label.
pub(crate) fn lock_names_line(s: &Strings, wait: &crate::wait::WriteWait) -> Text {
    let names = wait
        .names
        .iter()
        .map(Text::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    Text::fill(s.write_out_lock_names, &[&names, wait.label.as_str()])
}
