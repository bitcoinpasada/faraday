//! The sheets this feature raises: Already on the stick, a vault's name taken, Write out, Pull,
//! a stick file's menu, and its Rename popup and Details. Each is a dialog the Files page lays over itself through the sheet
//! template, at its own anchor.

use faraday_kernel::medium::Words;
use faraday_kernel::{FileId, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, Head, HeadTone, SheetModel};
use faraday_organisms::{
    ButtonModel, ButtonsModel, HoldModel, HoldTone, Icon, KeyFn, Offered, RowModel, Shown, Style,
};
use faraday_port::storage::StickId;
use faraday_port::values::Anchor;
use faraday_present::file_sheet::Sha;
use faraday_present::offer;
use faraday_strings::Strings;
use faraday_text::{Text, text};

use crate::present::control;
use crate::state::Sheet;
use crate::{Msg, Press, State, StickVisit, words};

/// The Overwrite hold of the name-taken sheet.
pub(crate) const HOLD_OVERWRITE: Anchor = Anchor {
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

/// The sheet on show with its anchor, none when none is.
pub(crate) fn sheet<'s>(
    state: &'s State,
    view: &View<'_>,
    show: &faraday_kernel::Show<'_>,
) -> Option<(Anchor, DialogModel<'s, Press>)> {
    let s: &'static Strings = show.strings();
    let m = view.facts.medium;
    if let Some(ask) = state.asks.first() {
        let gate = |p: Press| offer::<Press, StickVisit>(state, &Msg::Press(p.clone()), p, view);
        return Some((
            crate::ANCHORS[8],
            faraday_present::file_sheet::text_seed(
                ask.of.name.as_str(),
                gate(Press::LeaveText),
                gate(Press::LoadText),
                Press::LeaveText,
                scroll(8),
            ),
        ));
    }
    let which = state.sheet?;
    let head = |icon: Icon, tone: HeadTone, title: Text| Head {
        icon: icon.into(),
        tone: tone.paint(),
        title: Shown::made(title),
    };
    let (title, body, foot, n) = match which {
        Sheet::Taken => {
            let on = state.taken_on.clone()?;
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
                    Text::fill(s.visit_taken_already, &[Words::of(s, m).on_the()]),
                ),
                vec![Block::Rows(rows)],
                vec![
                    button(
                        state,
                        view,
                        s.visit_taken_cancel,
                        Style::Text,
                        Press::Cancel,
                    ),
                    button(
                        state,
                        view,
                        s.visit_taken_keep_both,
                        Style::Tonal,
                        Press::KeepBoth(on.clone()),
                    ),
                    button(
                        state,
                        view,
                        s.visit_taken_replace,
                        Style::Filled,
                        Press::Replace(on),
                    ),
                ],
                0,
            )
        }
        Sheet::NameTaken => {
            let t = state.names.front()?;
            // Each answer names the stick and the file asked about.
            let of_it = |answer: fn(StickId, FileId) -> Press| answer(t.stick.clone(), t.id);
            let says = match (&t.sha, &t.other) {
                (None, _) => Shown::plain(s.vault_taken_unreadable),
                (Some(_), Some(name)) => Shown::made(Text::fill(s.vault_taken_other, &[name])),
                (Some(_), None) => Shown::plain(s.vault_taken_unknown),
            };
            let mut body = vec![Block::Heading(says)];
            // Overwrite is offered only where the file on the stick could be read.
            if t.sha.is_some() {
                body.push(Block::Hold(HoldModel {
                    label: Shown::made(Text::fill(s.vault_taken_overwrite, &[&t.on_stick])),
                    tone: HoldTone::Error,
                    id: HOLD_OVERWRITE,
                    offered: offer::<Press, StickVisit>(
                        state,
                        &Msg::Press(of_it(Press::Overwrite)),
                        of_it(Press::Overwrite),
                        view,
                    ),
                }));
            }
            let beside = ButtonModel {
                label: Shown::made(Text::fill(s.vault_taken_beside, &[&t.beside])),
                ..button(state, view, "", Style::Filled, of_it(Press::Beside))
            };
            (
                head(
                    Icon::Warning,
                    HeadTone::Warning,
                    Text::fill(s.vault_taken_title, &[&t.name, Words::of(s, m).on_the()]),
                ),
                body,
                vec![
                    button(
                        state,
                        view,
                        s.visit_taken_cancel,
                        Style::Text,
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
                    Text::fill(s.write_out_lock_plug, &[Words::of(s, m).a_noun()])
                }
                None => Text::of(s.write_out_lock_here),
            };
            (
                head(
                    Icon::Export,
                    HeadTone::Primary,
                    Text::fill(s.write_out_target, &[Words::of(s, m).a_noun()]),
                ),
                vec![Block::Heading(Shown::made(then))],
                vec![
                    button(state, view, s.write_out_not_now, Style::Text, Press::Cancel),
                    button(state, view, s.write_out_lock, Style::Filled, Press::Lock),
                ],
                2,
            )
        }
        Sheet::File => {
            // The file's menu (F54), while the stick it was opened on lists it.
            let (id, name) = state.menu.as_ref()?;
            let stick = view.facts.sticks.listed.iter().find(|s| s.id == *id)?;
            let size = stick.files.iter().find(|(n, _)| n == name)?.1;
            let vault = stick.vaults.iter().any(|v| v == name);
            let line = text!(
                "{} · {}",
                words::stick_kind(s, name, vault),
                words::size_text(s, size).as_str()
            );
            let delete = Text::fill(s.file_menu_delete_from_medium, &[Words::of(s, m).noun()]);
            (
                head(Icon::File, HeadTone::Plain, name.clone()),
                vec![Block::Heading(Shown::made(line))],
                vec![
                    button(state, view, s.file_menu_cancel, Style::Text, Press::Cancel),
                    button(
                        state,
                        view,
                        s.file_menu_rename,
                        Style::Outlined,
                        Press::Rename,
                    ),
                    // Delete from the stick takes the error tone (F332 point 6).
                    control(
                        state,
                        view,
                        Shown::made(delete),
                        Style::Error,
                        Press::DeleteOne,
                        true,
                    ),
                    button(
                        state,
                        view,
                        s.file_menu_details,
                        Style::Outlined,
                        Press::Details,
                    ),
                ],
                4,
            )
        }
        Sheet::Rename => {
            let r = state.rename.as_ref()?;
            let made = crate::file_menu::checked(r);
            let line = made.as_ref().err().map(|why| Text::of(why.words(s)));
            let go = if matches!(made, Ok(Some(_))) {
                Style::Filled
            } else {
                Style::Outlined
            };
            return Some((
                crate::ANCHORS[5],
                bare(
                    faraday_present::file_sheet::rename(
                        r.from.as_str(),
                        &r.stem.read(0),
                        line,
                        offer::<Press, StickVisit>(
                            state,
                            &Msg::Press(Press::RenameField),
                            Press::RenameField,
                            view,
                        ),
                        Press::RenameName,
                        KeyFn::new(
                            faraday_organisms::Typing::Public(faraday_organisms::PublicField::Name),
                            Press::RenameKey,
                        ),
                    ),
                    vec![
                        button(state, view, s.rename_cancel, Style::Text, Press::Cancel),
                        button(state, view, s.rename_button, go, Press::RenameGo),
                    ],
                    5,
                ),
            ));
        }
        Sheet::StickName => {
            let n = state.naming.as_ref()?;
            let made = crate::stick_name::checked(s, n.typed.as_str());
            let (refused, note, go) = match &made {
                crate::stick_name::Label::Refused(why) => {
                    (Some(Text::of(why)), None, Style::Outlined)
                }
                crate::stick_name::Label::Written(w) if w.is_empty() => {
                    (None, Some(Text::of(s.stick_name_none)), Style::Filled)
                }
                crate::stick_name::Label::Written(w) => (
                    None,
                    (w.as_str() != n.typed.as_str())
                        .then(|| Text::fill(s.stick_name_written_as, &[w.as_str()])),
                    Style::Filled,
                ),
            };
            return Some((
                crate::ANCHORS[7],
                bare(
                    faraday_present::file_sheet::stick_name(
                        Text::fill(s.stick_name_button, &[Words::of(s, m).noun()]),
                        n.typed.as_str(),
                        refused,
                        note,
                        offer::<Press, StickVisit>(
                            state,
                            &Msg::Press(Press::StickNameField),
                            Press::StickNameField,
                            view,
                        ),
                        KeyFn::new(
                            faraday_organisms::Typing::Public(faraday_organisms::PublicField::Name),
                            Press::StickNameKey,
                        ),
                    ),
                    vec![
                        button(state, view, s.rename_cancel, Style::Text, Press::Cancel),
                        button(state, view, s.rename_button, go, Press::StickNameGo),
                    ],
                    7,
                ),
            ));
        }
        Sheet::Details => {
            let d = state.details.as_ref()?;
            let vault = view
                .facts
                .sticks
                .listed
                .iter()
                .find(|st| st.id == d.stick)
                .is_some_and(|st| st.vaults.contains(&d.name));
            let sha = match (&d.sha, &d.why) {
                (Some(sha), _) => Sha::Read(sha.0),
                (None, Some(why)) => Sha::NotRead(words::failure_text(show, &why.0)),
                (None, None) => Sha::Reading,
            };
            return Some((
                crate::ANCHORS[6],
                bare(
                    faraday_present::file_sheet::details(
                        d.name.as_str(),
                        words::stick_kind(s, &d.name, vault),
                        Some(d.size),
                        sha,
                    ),
                    vec![button(
                        state,
                        view,
                        s.details_close,
                        Style::Text,
                        Press::Cancel,
                    )],
                    6,
                ),
            ));
        }
        Sheet::Pull => {
            let listed = &view.facts.sticks.listed;
            let line = match listed.len() {
                0 => Text::fill(s.files_attached_unreadable, &[Words::of(s, m).noun()]),
                1 => Text::fill(s.pull_medium_attached, &[&listed[0].label]),
                k => Text::fill(
                    s.pull_attached,
                    &[&Text::num(k as u64), Words::of(s, m).nouns()],
                ),
            };
            (
                head(
                    Icon::Download,
                    HeadTone::Warning,
                    Text::fill(
                        s.pull_medium_to_reason,
                        &[Words::of(s, m).noun(), s.pull_default_reason],
                    ),
                ),
                vec![Block::Heading(Shown::made(line))],
                vec![button(
                    state,
                    view,
                    s.pull_cancel,
                    Style::Text,
                    Press::Cancel,
                )],
                3,
            )
        }
    };
    let anchor = crate::ANCHORS[n as usize];
    let mut dialog = bare(body, foot, n);
    dialog.sheet.head = Some(title);
    Some((anchor, dialog))
}

/// A sheet of the visit with no head: its blocks over its buttons; Cancel, a press beside it and
/// its close all cancel.
fn bare<'s>(
    body: Vec<Block<'s, Press>>,
    foot: Vec<ButtonModel<'s, Press>>,
    n: u32,
) -> DialogModel<'s, Press> {
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(body),
            foot: ButtonsModel::row(foot),
            beside: Some(Press::Cancel),
            close: faraday_organisms::Close::Press(Press::Cancel),
            scroll: scroll(n),
        },
        want: 0.0,
    }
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
