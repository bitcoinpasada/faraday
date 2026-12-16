//! Start (`docs/STARTER.md` §3.4): the restart from the stick, held while something attached or
//! the way the screen is shared could record it, with Check again and Continue anyway; this
//! computer's maker page. A screen declares: every part is the menu page's blocks.

use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::Role;
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, Head, SheetModel as Sheet};
use faraday_organisms::{
    ButtonModel, ButtonsModel, CautionModel, CautionSize, Close, HoldModel, HoldTone, Icon,
    Offered, QrModel, RowModel, Shown, Style, SwitchModel,
};
use faraday_port::Text;
use faraday_port::system::{Computer, ConcernKind, Os, SUSPEND_STARTS};
use faraday_present::{Present, offer};
use faraday_strings::{EN, fill};
use faraday_templates::menu_page::{Body, MenuPageModel, Section};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};

use crate::bitlocker::{Guard, KeyRead};
use crate::boot_menu;
use crate::hold::can_continue;
use crate::notes;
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
            Refusal::Printing => EN.starter_tpl_busy,
            Refusal::Permission => EN.starter_waiting_permission,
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

/// A numbered step's head: its number, then what to do.
fn step<'s>(n: usize, head: &str) -> Block<'s, Press> {
    Block::Heading(Shown::made(Text::of(&format!("{n}. {head}"))))
}

/// One line of a step, in the page's quiet type.
fn line<'s>(text: &'static str) -> Block<'s, Press> {
    Block::Fact {
        label: Shown::plain(text),
        value: Shown::plain(""),
        mono: false,
    }
}

/// The Write down rows and Print (`docs/STARTER.md` §3.4, F47): what to take to the BIOS.
fn notes_blocks<'s>(state: &State, view: &View<'_>, notes: &notes::Notes) -> Vec<Block<'s, Press>> {
    let mut blocks = vec![Block::Heading(Shown::plain(EN.starter_notes_label))];
    blocks.push(Block::Rows(
        notes
            .rows
            .iter()
            .map(|row| {
                let (value, paint) = match row.value {
                    Some(v) => (Shown::plain(v), Role::OnSurface.paint()),
                    None if row.try_keys.is_empty() => (
                        Shown::plain(EN.starter_notes_not_known),
                        Role::OnSurfaceVariant.paint(),
                    ),
                    None => (
                        Shown::made(Text::fill(
                            EN.starter_notes_try,
                            &[row.try_keys.join(" · ").as_str()],
                        )),
                        Role::OnSurfaceVariant.paint(),
                    ),
                };
                RowModel::info(Shown::plain(row.label), Shown::plain("")).trailing(value, paint)
            })
            .collect(),
    ));
    if let Some(why) = &state.print_failed {
        blocks.push(Block::Lost(CautionModel {
            text: Shown::made(why.clone()),
            size: CautionSize::Body,
        }));
    }
    blocks.push(Block::Buttons(vec![button(
        state,
        view,
        EN.starter_notes_print,
        Style::Tonal,
        Press::Print,
    )]));
    // With Print, on Windows with BitLocker on or suspended: the recovery key goes on the sheet
    // only where the person turns this on (F49).
    if state.bitlocker_offered(view).is_some() {
        blocks.push(Block::Switch(SwitchModel {
            on: state.include_key,
            offered: gate(state, view, Press::IncludeKey),
            label: Shown::plain(EN.starter_notes_include_key),
        }));
        if state.key_read != KeyRead::No {
            blocks.push(line(EN.starter_waiting_permission));
        }
    }
    blocks
}

/// BitLocker on the system drive (§6, F49), on Windows with it on, suspended or not read: its
/// state as Windows reads it, the one step it allows, never required, and, while the restart would
/// be held, the line that Windows may ask for the recovery key. Not read shows its state and that
/// line only.
fn bitlocker_blocks<'s>(state: &State, view: &View<'_>) -> Vec<Block<'s, Press>> {
    let offered = state.bitlocker_offered(view);
    if offered.is_none() && !state.bitlocker_unread(view) {
        return Vec::new();
    }
    let row = match state.drive.as_ref().filter(|d| !d.letter.is_empty()) {
        Some(d) => Text::fill(EN.starter_bitlocker_row, &[d.letter.as_str()]),
        None => Text::of(EN.starter_bitlocker_row_system),
    };
    let reads = match offered {
        None => Text::of(EN.starter_bitlocker_not_read),
        Some(d) if d.guard == Guard::On => Text::of(EN.starter_bitlocker_enabled),
        Some(d) => match d.starts_left {
            Some(0) => Text::of(EN.starter_bitlocker_suspended_until),
            Some(1) => Text::of(EN.starter_bitlocker_suspended_once),
            Some(n) => Text::fill(
                EN.starter_bitlocker_suspended_times,
                &[&Text::num(u64::from(n))],
            ),
            None => Text::of(EN.starter_bitlocker_suspended),
        },
    };
    let mut blocks = vec![Block::Rows(vec![RowModel::info(
        Shown::made(row),
        Shown::made(reads),
    )])];
    if offered.is_some() {
        if let Some(why) = &state.step_failed {
            blocks.push(Block::Lost(CautionModel {
                text: Shown::made(why.clone()),
                size: CautionSize::Body,
            }));
        }
        let (label, press) = if state.protected() {
            (EN.starter_bitlocker_suspend, Press::Suspend)
        } else {
            (EN.starter_bitlocker_resume, Press::Resume)
        };
        blocks.push(Block::Buttons(vec![button(
            state,
            view,
            label,
            Style::Tonal,
            press,
        )]));
        if state.stepping {
            blocks.push(line(EN.starter_waiting_permission));
        } else if state.protected() {
            blocks.push(Block::Fact {
                label: Shown::made(Text::fill(
                    EN.starter_bitlocker_suspend_note,
                    &[&Text::num(u64::from(SUSPEND_STARTS))],
                )),
                value: Shown::plain(""),
                mono: false,
            });
        }
    }
    if !state.stepping && state.restart_needs_key(view) {
        blocks.push(Block::Caution(CautionModel {
            text: Shown::plain(EN.starter_bitlocker_restart_warning),
            size: CautionSize::Body,
        }));
    }
    blocks
}

/// The receiver's line (§3.1a), which holds nothing: the warning, or a Bolt receiver's plain line.
fn receiver_line(view: &View<'_>) -> Option<&'static str> {
    let has = |k: ConcernKind| view.facts.system.concerns.iter().any(|c| c.kind == k);
    if has(ConcernKind::Receiver) {
        Some(EN.devices_receiver_notice)
    } else if has(ConcernKind::BoltReceiver) {
        Some(EN.devices_bolt_notice)
    } else {
        None
    }
}

/// The Start page (§3.4): what holds the restart, the guide of this computer, what to write down,
/// and the four steps, each with its button where it has one, with the phone code at the end.
fn page_blocks<'s>(state: &'s State, view: &View<'s>, c: &Computer) -> Vec<Block<'s, Press>> {
    let windows = c.os == Os::Windows;
    let mut blocks = Vec::new();
    if c.tpm_unlock {
        blocks.push(Block::Caution(CautionModel {
            text: Shown::plain(EN.starter_tpm_line),
            size: CautionSize::Body,
        }));
    }
    if c.arm {
        blocks.push(Block::Lost(CautionModel {
            text: Shown::plain(EN.starter_cannot_start_arm),
            size: CautionSize::Body,
        }));
        return blocks;
    }
    if !c.uefi {
        blocks.push(Block::Lost(CautionModel {
            text: Shown::plain(EN.starter_cannot_start_bios),
            size: CautionSize::Body,
        }));
    }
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
    if !holds.is_empty() {
        let mut buttons = vec![button(
            state,
            view,
            EN.starter_check_again,
            Style::Tonal,
            Press::CheckAgain,
        )];
        if can_continue(&holds) {
            buttons.push(button(
                state,
                view,
                EN.starter_continue_anyway,
                Style::Text,
                Press::ContinueAnyway,
            ));
        }
        blocks.push(Block::Buttons(buttons));
        blocks.push(guide_link(
            state,
            view,
            "screens-that-record",
            EN.starter_start_screens,
        ));
    }
    if let Some(line) = receiver_line(view) {
        blocks.push(Block::Caution(CautionModel {
            text: Shown::plain(line),
            size: CautionSize::Body,
        }));
    }
    if let Some(id) = phone::guide(view) {
        let general = if windows {
            EN.starter_start_windows
        } else {
            EN.starter_start_linux
        };
        // A maker's page is titled as the page is.
        let label = faraday_guide::start::page(id)
            .filter(|_| id.starts_with("maker-"))
            .map_or(general, |page| page.title);
        blocks.push(Block::Rows(vec![RowModel::opens(
            Shown::plain(label),
            Shown::plain(""),
            gate(state, view, Press::Guide(Text::of(id))),
        )]));
    }
    blocks.push(guide_link(
        state,
        view,
        "secure-boot-bitlocker",
        EN.starter_start_secure_boot_bitlocker,
    ));
    // Another encryption product not yet confirmed closes the way on (§6.4).
    let other = view.facts.system.other_encryption.as_ref();
    let open = other.is_some() && !state.rescue_confirmed;
    if open && let Some(other) = other {
        blocks.push(Block::Caution(CautionModel {
            text: Shown::made(Text::fill(EN.starter_other_found, &[other.as_str()])),
            size: CautionSize::Body,
        }));
        blocks.push(Block::Buttons(vec![button(
            state,
            view,
            EN.starter_other_confirm,
            Style::Tonal,
            Press::Rescue,
        )]));
    }
    if let Some(notes) = notes::Notes::for_computer(c) {
        blocks.extend(notes_blocks(state, view, &notes));
    }
    blocks.extend(bitlocker_blocks(state, view));
    let primary = if !open && holds.is_empty() {
        Style::Filled
    } else {
        Style::Tonal
    };
    // 1. Restart into the firmware's settings.
    blocks.push(step(1, EN.starter_restart));
    if let Some(why) = &state.failed {
        blocks.push(Block::Lost(CautionModel {
            text: Shown::made(why.clone()),
            size: CautionSize::Body,
        }));
    }
    blocks.push(Block::Buttons(vec![button(
        state,
        view,
        EN.starter_restart,
        primary,
        Press::RestartFirmware,
    )]));
    // 2. The firmware's steps.
    let off = c.secure_boot == Some(false);
    blocks.push(step(
        2,
        if off {
            EN.starter_secure_boot_already_off
        } else {
            EN.starter_secure_boot_turn_off
        },
    ));
    blocks.push(line(EN.starter_fast_boot));
    blocks.push(line(notes::not_found(c.os)));
    // 3. Start from the stick. Windows' Use a device is reached from Windows, and is offered only
    // while Windows reports Secure Boot off (F33): the boot menu key otherwise.
    blocks.push(step(3, EN.starter_boot_from_stick));
    let use_a_device = !windows || off;
    blocks.push(line(if use_a_device && windows {
        EN.starter_boot_how_windows
    } else {
        EN.starter_boot_how
    }));
    let disk = stick(view);
    if use_a_device && disk.is_some() {
        blocks.push(Block::Buttons(vec![button(
            state,
            view,
            EN.starter_restart_choose_device,
            primary,
            Press::Restart,
        )]));
    }
    if let Some(entry) = disk.and_then(|d| boot_menu::entry(d.vendor.as_str(), d.model.as_str(), c))
    {
        blocks.push(Block::Fact {
            label: Shown::plain(EN.starter_boot_menu_label),
            value: Shown::made(Text::fill(EN.starter_boot_menu_value, &[entry.as_str()])),
            mono: false,
        });
    }
    // 4. Afterwards: the last step, shown always (F33).
    blocks.push(step(
        4,
        if windows {
            EN.starter_afterwards_windows
        } else {
            EN.starter_afterwards
        },
    ));
    // The same page on a phone.
    if let (Some(code), Some(address)) = (state.phone.as_ref(), phone::address(view)) {
        blocks.push(Block::Heading(Shown::plain(EN.starter_on_a_phone)));
        blocks.push(Block::Code(QrModel {
            code,
            caption: Shown::made(Text::of(&address)),
        }));
    }
    blocks
}

impl Present for StarterStart {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        let blocks = match view.facts.system.computer.as_ref() {
            Some(c) => page_blocks(state, view, c),
            None => vec![Block::Heading(Shown::plain(EN.starter_computer_unknown))],
        };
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
