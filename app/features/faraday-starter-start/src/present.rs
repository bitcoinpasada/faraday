//! Start (`docs/STARTER.md` §3.4): the restart from the stick, held while something attached or
//! the way the screen is shared could record it, with Check again and Continue anyway; this
//! computer's maker page. A screen declares: every part is the menu page's blocks.

use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::Role;
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, Head, SheetModel as Sheet};
use faraday_organisms::{
    ButtonModel, ButtonsModel, CautionModel, CautionSize, Close, HoldModel, HoldTone, Icon,
    Offered, QrModel, RowModel, Shown, Style,
};
use faraday_port::Text;
use faraday_port::system::Os;
use faraday_present::{Present, offer};
use faraday_strings::{EN, fill};
use faraday_templates::menu_page::{Body, MenuPageModel, Section};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};

use crate::hold::can_continue;
use crate::phone;
use crate::state::stick;
use crate::{
    HOLD_LET_THROUGH, HOLD_RESTART, LET_THROUGH, Model, Msg, Press, RESTART, Refusal, RestartTo,
    SCROLL, SheetModel, StarterStart, State,
};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        Line::Fixed(match self {
            Refusal::Held => EN.starter_held_refused,
            Refusal::NoStick => EN.starter_start_no_stick,
            Refusal::VirtualMachine => EN.starter_start_vm_never,
            Refusal::Busy => EN.starter_start_busy,
        })
    }
}

impl Refused for Refusal {}

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, StarterStart>(state, &Msg::Press(press.clone()), press, view)
}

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
        offered: gate(state, view, press),
        chosen: false,
        icon: None,
    }
}

/// A row that opens a start guide, by its id: the ask goes up and the guide shows it (§3.1a).
fn guide_link<'s>(
    state: &State,
    view: &View<'_>,
    id: &'static str,
    label: &'static str,
) -> Block<'s, Press> {
    Block::Rows(vec![RowModel::opens(
        Shown::plain(label),
        Shown::plain(""),
        gate(state, view, Press::Guide(Text::of(id))),
    )])
}

impl Present for StarterStart {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        let mut blocks = vec![Block::Heading(Shown::plain(EN.starter_restart_stick))];
        let holds = state.held(view);
        for h in &holds {
            blocks.push(Block::Lost(CautionModel {
                text: Shown::made(Text::of(&h.words())),
                size: CautionSize::Body,
            }));
            // A TV or a KVM switch is let through on its own sheet, by its id (§3.1a).
            if let Some(id) = h.let_through() {
                blocks.push(Block::Buttons(vec![button(
                    state,
                    view,
                    EN.starter_continue_anyway,
                    Style::Text,
                    Press::LetThroughAsk(id.clone()),
                )]));
            }
        }
        if let Some(line) = &state.failed {
            blocks.push(Block::Lost(CautionModel {
                text: Shown::made(line.clone()),
                size: CautionSize::Body,
            }));
        }
        if stick(view).is_some() {
            blocks.push(Block::Caution(CautionModel {
                text: Shown::plain(EN.starter_restart_save),
                size: CautionSize::Body,
            }));
        } else {
            blocks.push(Block::Caution(CautionModel {
                text: Shown::plain(EN.starter_start_no_stick),
                size: CautionSize::Body,
            }));
        }
        let mut buttons = Vec::new();
        if holds.is_empty() {
            buttons.push(button(
                state,
                view,
                EN.starter_restart_now,
                Style::Filled,
                Press::Restart,
            ));
        } else {
            buttons.push(button(
                state,
                view,
                EN.starter_check_again,
                Style::Tonal,
                Press::CheckAgain,
            ));
            if can_continue(&holds) {
                buttons.push(button(
                    state,
                    view,
                    EN.starter_continue_anyway,
                    Style::Text,
                    Press::ContinueAnyway,
                ));
            }
        }
        blocks.push(Block::Buttons(buttons));
        if !holds.is_empty() {
            blocks.push(guide_link(
                state,
                view,
                "screens-that-record",
                EN.starter_start_screens,
            ));
        }
        let page = MenuPageModel::new(
            SCROLL,
            1,
            vec![Section {
                label: None,
                body: Body::Block(Content(blocks)),
            }],
            Panes {
                left: Left::Session(Mode::Page),
                tile: Tile::Fill,
                narrow: Narrow::OneColumn,
                tile_scroll: SCROLL,
            },
        );
        Model { page }
    }
}

/// The Restart sheet (`docs/STARTER.md` §3.1, §3.4 step 2, §7.3): where the restart goes, that it
/// restarts now and that the stick stays in, and Cancel beside Restart. None while it is not up.
/// The restart is held, with no Restart button, while something holds it: Home and the page
/// refuse before the sheet opens, and the button is offered as the one gate decides (F136).
#[must_use]
pub fn sheet<'s>(state: &'s State, view: &View<'s>) -> Option<SheetModel<'s>> {
    let to = state.sheet?;
    let title = match to {
        RestartTo::Firmware => EN.starter_restart,
        RestartTo::Stick => EN.starter_restart_stick,
    };
    let windows = view
        .facts
        .system
        .computer
        .as_ref()
        .is_some_and(|c| c.os == Os::Windows);
    let mut body = vec![
        Block::Caution(CautionModel {
            text: Shown::plain(EN.starter_restart_save),
            size: CautionSize::Body,
        }),
        Block::Fact {
            label: Shown::plain(EN.starter_restart_keep_stick),
            value: Shown::plain(""),
            mono: false,
        },
    ];
    if to == RestartTo::Stick && windows {
        body.push(Block::Fact {
            label: Shown::plain(EN.starter_restart_windows_menu),
            value: Shown::plain(""),
            mono: false,
        });
    }
    // BitLocker on or not read: the restart is a hold under the warning, with no Restart button
    // beside it (F136).
    let needs_key = state.restart_needs_key(view);
    if needs_key {
        body.push(Block::Caution(CautionModel {
            text: Shown::plain(EN.starter_bitlocker_restart_warning),
            size: CautionSize::Body,
        }));
    }
    if to == RestartTo::Stick && !windows {
        body.push(guide_link(
            state,
            view,
            "boot-entry",
            EN.starter_start_boot_entry,
        ));
    }
    if let (Some(code), Some(address)) = (state.phone.as_ref(), phone::address(view)) {
        body.push(Block::Code(QrModel {
            code,
            caption: Shown::made(Text::of(&address)),
        }));
    }
    if needs_key {
        body.push(Block::Hold(HoldModel {
            label: Shown::plain(if state.bitlocker_unread(view) {
                EN.starter_restart_unread_hold
            } else {
                EN.starter_restart_without_key_hold
            }),
            tone: HoldTone::Error,
            id: HOLD_RESTART,
            offered: gate(state, view, Press::RestartNow),
        }));
    }
    let go = ButtonModel::new(
        Shown::plain(EN.starter_restart_now),
        Style::Filled,
        gate(state, view, Press::RestartNow),
    );
    let cancel = ButtonModel::new(
        Shown::plain(EN.starter_cancel),
        Style::Tonal,
        Offered::Yes(Press::CancelRestart),
    );
    let foot = if needs_key {
        vec![cancel]
    } else {
        vec![cancel, go]
    };
    Some(SheetModel {
        dialog: DialogModel {
            sheet: Sheet {
                head: Some(Head {
                    icon: Icon::Power.into(),
                    tone: Role::OnSurface.paint(),
                    title: Shown::plain(title),
                }),
                body: Content(body),
                foot: ButtonsModel::row(foot),
                beside: Some(Press::CancelRestart),
                close: Close::Press(Press::CancelRestart),
                scroll: RESTART,
            },
            want: 0.0,
        },
    })
}

/// The Let through sheet (`docs/STARTER.md` §3.1a): Continue anyway on a TV or a KVM switch, asked
/// once and naming the item, a hold to let it through until the app is closed, and Cancel. None
/// while it is not up, or where the item is gone.
#[must_use]
pub fn let_through_sheet<'s>(state: &'s State, view: &View<'s>) -> Option<SheetModel<'s>> {
    let id = state.asking.as_ref()?;
    let hold = state
        .held(view)
        .into_iter()
        .find(|h| h.let_through() == Some(id))?;
    let name = view
        .facts
        .system
        .concerns
        .iter()
        .find(|c| &c.id == id)
        .map(|c| c.name.as_str().trim())
        .filter(|n| !n.is_empty());
    let ask = match name {
        Some(name) => fill(EN.starter_let_through_ask, &[name]),
        None => fill(EN.starter_let_through_ask, &[hold.words().as_str()]),
    };
    let body = vec![
        Block::Lost(CautionModel {
            text: Shown::made(Text::of(&hold.words())),
            size: CautionSize::Body,
        }),
        Block::Fact {
            label: Shown::plain(EN.starter_let_through_until),
            value: Shown::plain(""),
            mono: false,
        },
        Block::Caution(CautionModel {
            text: Shown::plain(EN.starter_let_through_case),
            size: CautionSize::Body,
        }),
        // The way past is a hold under the case it is for (F136).
        Block::Hold(HoldModel {
            label: Shown::plain(EN.starter_let_through_hold),
            tone: HoldTone::Warning,
            id: HOLD_LET_THROUGH,
            offered: gate(state, view, Press::LetThrough),
        }),
    ];
    let cancel = ButtonModel::new(
        Shown::plain(EN.starter_cancel),
        Style::Tonal,
        Offered::Yes(Press::CancelLetThrough),
    );
    Some(SheetModel {
        dialog: DialogModel {
            sheet: Sheet {
                head: Some(Head {
                    icon: Icon::Warning.into(),
                    tone: Role::Warning.paint(),
                    title: Shown::made(Text::of(&ask)),
                }),
                body: Content(body),
                foot: ButtonsModel::row(vec![cancel]),
                beside: Some(Press::CancelLetThrough),
                close: Close::Press(Press::CancelLetThrough),
                scroll: LET_THROUGH,
            },
            want: 0.0,
        },
    })
}
