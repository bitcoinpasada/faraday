//! The file menu, the Rename popup and the Details sheet of a file: what `present` hands the
//! kit (`main`'s `menu_sheet`, `rename_sheet` and `details_sheet`).

use faraday_kernel::View;
use faraday_kernel::session::FileKind;
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, HoldModel, HoldTone, KeyFn, Shown, Style};
use faraday_port::values::Anchor;
use faraday_present::file_sheet::Sha;
use faraday_strings::EN;
use faraday_text::Text;

use crate::offers;
use crate::present::{gate, kind_name};
use crate::rename;
use crate::update::{Loss, held, loss, offered_in};
use crate::{FilesPress, Press, State};

pub(crate) const HOLD: Anchor = Anchor {
    scope: "files.FileSheet",
    n: 4,
};

pub(crate) const SCROLL: Anchor = Anchor {
    scope: "files.FileSheet",
    n: 3,
};

pub(crate) fn button<'s>(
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

pub(crate) fn dialog<'s>(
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

/// The sheet that is up, if one is: its file's menu, its Rename popup, its Details, its Add to
/// vault or its Delete.
pub(crate) fn sheet<'s>(state: &'s State, view: &View<'s>) -> Option<DialogModel<'s, Press>> {
    let menus = &state.menus;
    let file_of = |id| held(view, id);
    if let Some(r) = &menus.rename {
        let outbox = view.session.outbox();
        let (_, file) = file_of(r.file)?;
        let made = rename::check(r, outbox);
        let error = match (&made, &r.refused) {
            (Err(why), _) => Some(why.words(view.facts.medium)),
            (Ok(_), Some(words)) => Some(words.clone()),
            (Ok(_), None) => None,
        };
        let blocks = faraday_present::file_sheet::rename(
            file.name.as_str(),
            &r.stem.read(0),
            error,
            gate(state, view, FilesPress::Field),
            |p| Press::Files(FilesPress::Name(p)),
            KeyFn::new(
                faraday_organisms::Typing::Public(faraday_organisms::PublicField::Name),
                |t| Press::Files(FilesPress::NameKey(t)),
            ),
        );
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
    if let Some(d) = &menus.details {
        let (_, file) = file_of(d.file)?;
        let sha = match (&d.sha, &d.why) {
            (Some(sha), _) => Sha::Read(*sha),
            (None, Some(why)) => Sha::NotRead(why.clone()),
            (None, None) => Sha::Reading,
        };
        let blocks = faraday_present::file_sheet::details(
            file.name.as_str(),
            kind_name(file.kind),
            d.size,
            sha,
        );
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
    if let Some(id) = menus.adding {
        let (_, file) = file_of(id)?;
        let blocks = vec![
            Block::Headline(Shown::made(Text::fill(
                EN.add_to_vault_title,
                &[file.name.as_str()],
            ))),
            Block::Heading(Shown::plain(if file.kind == FileKind::Words {
                EN.add_to_vault_as_key
            } else {
                EN.add_to_vault_as_note
            })),
        ];
        return Some(dialog(
            blocks,
            vec![
                button(
                    state,
                    view,
                    EN.add_to_vault_cancel,
                    Style::Text,
                    FilesPress::Close,
                ),
                button(
                    state,
                    view,
                    EN.add_to_vault_button,
                    Style::Filled,
                    FilesPress::AddGo,
                ),
            ],
        ));
    }
    if let Some(id) = menus.deleting {
        let (_, file) = file_of(id)?;
        let vault = file.kind == FileKind::Vault;
        let lost = match loss(state, view, id) {
            Some(Loss::Since(label)) => {
                Shown::made(Text::fill(EN.outbox_delete_vault_since, &[label.as_str()]))
            }
            _ if vault => Shown::plain(EN.outbox_delete_vault_none),
            _ => Shown::plain(EN.outbox_delete_file_none),
        };
        let blocks = vec![
            Block::Headline(Shown::made(Text::fill(
                EN.outbox_delete_title,
                &[file.name.as_str()],
            ))),
            Block::Heading(lost),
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
    let shares = offers::share_files(view);
    for offer in offered_in(menus, view, id) {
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
        if loss(state, view, id).is_some() {
            EN.files_delete
        } else {
            EN.files_remove
        },
        Style::Outlined,
        FilesPress::Remove(id),
    ));
    Some(dialog(blocks, foot))
}
