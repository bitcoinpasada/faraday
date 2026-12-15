use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{
    ButtonModel, ButtonsModel, CautionModel, CautionSize, ChoiceModel, HoldModel, HoldTone,
    Offered, OptionRow, RowModel, Shown, Style,
};
use faraday_port::Text;
use faraday_present::{Present, offer, randomness_row};
use faraday_strings::EN;

use crate::facts::is_image;
use crate::said::judged_line;
use crate::state::{Backup, Page};
use crate::{ENROL, Model, Msg, Press, Refusal, SIGN, SecureBoot, State, scroll};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Refusal::Practice => Line::Fixed(show.strings().practice_refused),
            Refusal::Waiting => Line::Fixed(show.strings().flow_refused_running),
        }
    }
}

impl Refused for Refusal {}

fn button<'s>(
    state: &State,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
) -> ButtonModel<'s, Press> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: offer::<Press, SecureBoot>(state, &Msg::Press(press.clone()), press, view),
        chosen: false,
        icon: None,
    }
}

fn hold<'s>(
    state: &State,
    view: &View<'_>,
    label: &'static str,
    id: faraday_port::values::Anchor,
    press: Press,
) -> Block<'s, Press> {
    Block::Hold(HoldModel {
        label: Shown::plain(label),
        tone: HoldTone::Warning,
        id,
        offered: offer::<Press, SecureBoot>(state, &Msg::Press(press.clone()), press, view),
    })
}

fn dialog<'s>(
    blocks: Vec<Block<'s, Press>>,
    foot: Vec<ButtonModel<'s, Press>>,
    scroll: faraday_port::values::Anchor,
) -> DialogModel<'s, Press> {
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(blocks),
            foot: ButtonsModel::row(foot),
            beside: Some(Press::Close),
            close: faraday_organisms::Close::Press(Press::Close),
            scroll,
        },
        want: 0.0,
    }
}

impl Present for SecureBoot {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        if state.subject.is_none() {
            return Model { sheet: None };
        }
        let sheet = match state.page {
            Page::Keys => keys(state, view),
            Page::Images => images(state, view, show),
            Page::Sign(_) => sign(state, view),
        };
        Model { sheet: Some(sheet) }
    }
}

/// The record's enrolment controls (`main`'s `secure_boot_rows`).
fn keys<'s>(state: &'s State, view: &View<'s>) -> DialogModel<'s, Press> {
    let mut blocks = vec![Block::Headline(Shown::plain(EN.vault_secure_boot))];
    if let Some(shown) = &state.shown {
        blocks.push(Block::Fact {
            label: Shown::plain(EN.vault_owner_guid),
            value: Shown::plain(&shown.owner),
            mono: true,
        });
        for (label, name) in [EN.vault_pk, EN.vault_kek, EN.vault_db]
            .into_iter()
            .zip(&shown.names)
        {
            blocks.push(Block::Fact {
                label: Shown::plain(label),
                value: Shown::plain(name),
                mono: false,
            });
        }
    }
    blocks.push(Block::Heading(Shown::plain(EN.vault_enrolment_adds)));
    let option = |label: &'static str, own: bool| OptionRow {
        name: Shown::plain(label),
        line: Shown::plain(""),
        on: state.own_only == own,
        press: Press::OwnOnly(own),
        tip: None,
    };
    blocks.push(Block::Choose(ChoiceModel {
        rows: vec![
            option(EN.vault_windows_compatible, false),
            option(EN.vault_own_keys_only, true),
        ],
        more: None,
        enabled: true,
    }));
    blocks.push(Block::Caution(CautionModel {
        text: Shown::plain(if state.own_only {
            EN.vault_own_keys_only_warning
        } else {
            EN.vault_yours_with_microsoft
        }),
        size: CautionSize::Body,
    }));
    if let Some(backup) = state.backup {
        blocks.extend(backup_row(state, view, backup));
    }
    let mut foot = Vec::new();
    if state.waits() {
        foot.push(button(
            state,
            view,
            EN.backup_flow_first,
            Style::Filled,
            Press::BackUp,
        ));
    } else {
        blocks.push(randomness(state, view));
        // Neither list holds Microsoft's third-party certificates, so writing the files is a
        // hold.
        blocks.push(hold(
            state,
            view,
            EN.vault_hold_for_enrolment_files,
            ENROL,
            Press::Enrol,
        ));
    }
    foot.push(button(
        state,
        view,
        EN.vault_sign_or_check,
        Style::Tonal,
        Press::Images,
    ));
    foot.push(button(
        state,
        view,
        EN.vault_back_to_the_vault,
        Style::Outlined,
        Press::Close,
    ));
    dialog(blocks, foot, scroll(0))
}

/// The Backup row of keys made in the backup flow (`docs/BACKUP-FLOW.md` §8, `main`'s
/// `backup_row`): how many places are written, and **Continue the backup** until every one is.
fn backup_row<'s>(state: &State, view: &View<'_>, backup: Backup) -> Vec<Block<'s, Press>> {
    let label = Shown::plain(EN.backup_flow_row);
    if backup.all {
        return vec![Block::Fact {
            label,
            value: Shown::plain(EN.backup_flow_row_all),
            mono: false,
        }];
    }
    let value = if backup.written == 0 {
        Shown::plain(EN.backup_flow_row_none)
    } else {
        Shown::made(Text::fill(
            EN.backup_flow_row_some,
            &[
                &Text::num(backup.written as u64),
                &Text::num(backup.places as u64),
            ],
        ))
    };
    vec![
        Block::Warned { label, value },
        Block::Buttons(vec![button(
            state,
            view,
            EN.backup_flow_continue,
            Style::Tonal,
            Press::BackUp,
        )]),
    ]
}

/// The Randomness row above a hold whose signatures are blinded by the system's randomness
/// (`docs/OWN-RANDOMNESS.md` §8.1, rows 9 and 10).
fn randomness<'s>(state: &State, view: &View<'_>) -> Block<'s, Press> {
    let press = Press::Randomness;
    let offered = offer::<Press, SecureBoot>(state, &Msg::Press(press.clone()), press, view);
    randomness_row(view, offered)
}

/// Sign or check: each EFI image of the Inbox with Sign and Check, the last check's line.
fn images<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> DialogModel<'s, Press> {
    let mut blocks = vec![Block::Headline(Shown::plain(EN.vault_sign_or_check))];
    let session: &'s dyn faraday_kernel::session::Read = view.session;
    let files: Vec<_> = session
        .inbox()
        .iter()
        .filter(|f| is_image(f.name.as_str()))
        .collect();
    if files.is_empty() {
        let from = show.medium(view.facts.medium).from_the();
        blocks.push(Block::Empty(EmptyModel {
            line: Shown::made(Text::fill(EN.vault_no_efi_image, &[from])),
            ways: Vec::new(),
        }));
    }
    for f in &files {
        let sign_label = if state.waits() {
            EN.backup_flow_first
        } else {
            EN.vault_sign
        };
        let sign = if state.waits() {
            Press::BackUp
        } else {
            Press::Pick(f.id)
        };
        blocks.push(Block::Rows(vec![RowModel {
            headline: Shown::plain(&f.name),
            supporting: Shown::plain(""),
            trailing: None,
            offered: Offered::No,
            chosen: false,
            whole: false,
            chevron: false,
        }]));
        blocks.push(Block::Buttons(vec![
            button(state, view, sign_label, Style::Tonal, sign),
            button(
                state,
                view,
                EN.vault_check,
                Style::Outlined,
                Press::Check(f.id),
            ),
        ]));
    }
    if let Some(line) = &state.checked {
        blocks.push(Block::Heading(Shown::plain(line)));
    }
    let foot = vec![button(
        state,
        view,
        EN.vault_back_to_the_keys,
        Style::Outlined,
        Press::Images,
    )];
    dialog(blocks, foot, scroll(1))
}

/// The page that signs the image picked: the release check's line, then the hold.
fn sign<'s>(state: &'s State, view: &View<'s>) -> DialogModel<'s, Press> {
    let mut blocks = vec![Block::Headline(Shown::plain(EN.vault_sign_or_check))];
    if let Some((_, judged)) = &state.picked {
        let line = match judged_line(judged) {
            Line::Fixed(s) => Shown::plain(s),
            Line::Filled(t) => Shown::made(t),
        };
        if judged.passed() {
            blocks.push(Block::Heading(line));
            blocks.push(randomness(state, view));
            blocks.push(hold(state, view, EN.vault_hold_to_sign, SIGN, Press::Sign));
        } else {
            blocks.push(Block::Lost(CautionModel {
                text: line,
                size: CautionSize::Body,
            }));
        }
    }
    let foot = vec![button(
        state,
        view,
        EN.vault_back,
        Style::Outlined,
        Press::Back,
    )];
    dialog(blocks, foot, scroll(2))
}
