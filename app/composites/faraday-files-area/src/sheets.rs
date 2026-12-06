//! The file menu, the Rename popup and the Details sheet of a file: what `present` hands the
//! kit (`main`'s `menu_sheet`, `rename_sheet` and `details_sheet`).

use faraday_kernel::View;
use faraday_kernel::session::FileKind;
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, FieldModel, HoldModel, HoldTone, Shown, Style};
use faraday_port::values::Anchor;
use faraday_strings::EN;
use faraday_text::Text;

use crate::offers;
use crate::present::{gate, kind_name};
use crate::rename;
use crate::update::{held, loses, offered};
use crate::{FilesPress, Press, State};

const HOLD: Anchor = Anchor {
    scope: "files.FileSheet",
    n: 4,
};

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
            close: faraday_organisms::Close::Press(Press::Files(FilesPress::Close)),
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
                keys: faraday_organisms::KeyFn::root(),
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
                    Style::Outlined,
                    FilesPress::Close,
                ),
                button(state, view, EN.rename_button, go, FilesPress::RenameGo),
            ],
        ));
    }
    if let Some(d) = &menus.details {
        let (_, file) = file_of(d.file)?;
        let mut blocks = vec![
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
        if let Some(size) = d.size {
            blocks.push(Block::Fact {
                label: Shown::plain(EN.details_size),
                value: Shown::made(Text::fill(EN.details_bytes, &[&size.to_string()])),
                mono: false,
            });
        }
        let sha = match (&d.sha, &d.why) {
            (Some(sha), _) => sha_text(sha),
            (None, Some(why)) => Text::fill(EN.details_not_read, &[why.as_str()]),
            (None, None) => Text::of(EN.details_reading),
        };
        blocks.push(Block::Fact {
            label: Shown::plain(EN.details_sha),
            value: Shown::made(sha),
            mono: true,
        });
        return Some(dialog(
            blocks,
            vec![button(
                state,
                view,
                EN.details_close,
                Style::Outlined,
                FilesPress::Close,
            )],
        ));
    }
    if let Some(id) = menus.deleting {
        let (_, file) = file_of(id)?;
        let vault = file.kind == FileKind::Vault;
        let blocks = vec![
            Block::Headline(Shown::made(Text::fill(
                EN.outbox_delete_title,
                &[file.name.as_str()],
            ))),
            Block::Heading(Shown::plain(if vault {
                EN.outbox_delete_vault_none
            } else {
                EN.outbox_delete_file_none
            })),
            Block::Hold(HoldModel {
                label: Shown::plain(if vault {
                    EN.outbox_delete_hold_vault
                } else {
                    EN.outbox_delete_hold_file
                }),
                tone: HoldTone::Warning,
                id: HOLD,
                offered: gate(state, view, FilesPress::DeleteHold),
            }),
        ];
        return Some(dialog(
            blocks,
            vec![button(
                state,
                view,
                EN.outbox_delete_cancel,
                Style::Outlined,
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
        Style::Outlined,
        FilesPress::Close,
    )];
    let shares = offers::share_files(view);
    for offer in offered(view, id) {
        foot.push(ButtonModel {
            label: Shown::made(offers::label(offer, shares)),
            style: Style::Outlined,
            offered: gate(state, view, FilesPress::Offer(offer)),
            chosen: false,
            icon: None,
        });
    }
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
        if loses(file, waits) {
            EN.files_delete
        } else {
            EN.files_remove
        },
        Style::Outlined,
        FilesPress::Remove(id),
    ));
    Some(dialog(blocks, foot))
}

/// A SHA-256 as it is shown: its hex in groups of eight, as `main`'s Details showed it.
fn sha_text(sha: &[u8; 32]) -> Text {
    let hex = faraday_crypto::hex::encode_string(sha);
    let groups: Vec<&str> = hex
        .as_str()
        .as_bytes()
        .chunks(8)
        .filter_map(|g| core::str::from_utf8(g).ok())
        .collect();
    Text::of(groups.join(" ").as_str())
}
