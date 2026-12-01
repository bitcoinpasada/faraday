//! The file menu, the Rename popup and the Details sheet of a file: what `present` hands the
//! kit (`main`'s `menu_sheet`, `rename_sheet` and `details_sheet`).

use faraday_kernel::View;
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, FieldModel, Shown, Style};
use faraday_port::values::Anchor;
use faraday_strings::EN;
use faraday_text::Text;

use crate::present::{gate, kind_name};
use crate::rename;
use crate::update::held;
use crate::{FilesPress, Press, State};

const SCROLL: Anchor = Anchor {
    scope: "files.FileSheet",
    n: 3,
};

fn button<'s>(
    state: &State,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: FilesPress,
) -> ButtonModel<'s, Press> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: gate(state, view, press),
        chosen: false,
        icon: None,
    }
}

fn dialog<'s>(
    blocks: Vec<Block<'s, Press>>,
    foot: Vec<ButtonModel<'s, Press>>,
) -> DialogModel<'s, Press> {
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(blocks),
            foot: ButtonsModel::row(foot),
            beside: Some(Press::Files(FilesPress::Close)),
            scroll: SCROLL,
        },
        want: 0.0,
    }
}

/// The sheet that is up, if one is: its file's menu, its Rename popup or its Details.
pub(crate) fn sheet<'s>(state: &State, view: &View<'s>) -> Option<DialogModel<'s, Press>> {
    let menus = &state.menus;
    let file_of = |id| held(view, id);
    if let Some(r) = &menus.rename {
        let outbox = view.session.outbox();
        let (_, file) = file_of(r.file)?;
        let made = rename::check(r, outbox);
        let error = match (&made, &r.refused) {
            (Err(why), _) => Some(why.words()),
            (Ok(_), Some(words)) => Some(words.clone()),
            (Ok(_), None) => None,
        };
        let blocks = vec![
            Block::Headline(Shown::made(Text::fill(
                EN.rename_title,
                &[file.name.as_str()],
            ))),
            Block::Field(FieldModel {
                edit: None,
                label: None,
                text: Shown::made(Text::of(r.stem.as_str())),
                focused: true,
                error: error.map(Shown::made),
                offered: gate(state, view, FilesPress::Field),
            }),
        ];
        let go = if matches!(made, Ok(Some(_))) {
            Style::Filled
        } else {
            Style::Outlined
        };
        return Some(dialog(
            blocks,
            vec![
                button(
                    state,
                    view,
                    EN.rename_cancel,
                    Style::Text,
                    FilesPress::Close,
                ),
                button(state, view, EN.rename_button, go, FilesPress::RenameGo),
            ],
        ));
    }
    if let Some(id) = menus.details {
        let (_, file) = file_of(id)?;
        let blocks = vec![
            Block::Headline(Shown::plain(EN.file_menu_details)),
            Block::Fact {
                label: Shown::plain(EN.details_name),
                value: Shown::made(Text::of(file.name.as_str())),
                mono: false,
            },
            Block::Fact {
                label: Shown::plain(EN.details_kind),
                value: Shown::plain(kind_name(file.kind)),
                mono: false,
            },
        ];
        return Some(dialog(
            blocks,
            vec![button(
                state,
                view,
                EN.details_close,
                Style::Text,
                FilesPress::Close,
            )],
        ));
    }
    let id = menus.menu?;
    let (waits, file) = file_of(id)?;
    let blocks = vec![Block::Headline(Shown::made(Text::of(file.name.as_str())))];
    let mut foot = vec![button(
        state,
        view,
        EN.file_menu_cancel,
        Style::Text,
        FilesPress::Close,
    )];
    if waits {
        foot.push(button(
            state,
            view,
            EN.file_menu_rename,
            Style::Outlined,
            FilesPress::Rename(id),
        ));
    }
    foot.push(button(
        state,
        view,
        EN.file_menu_details,
        Style::Outlined,
        FilesPress::Details(id),
    ));
    foot.push(button(
        state,
        view,
        EN.files_remove,
        Style::Outlined,
        FilesPress::Remove(id),
    ));
    Some(dialog(blocks, foot))
}
