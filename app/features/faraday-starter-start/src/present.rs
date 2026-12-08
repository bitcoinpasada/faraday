//! Start (`docs/STARTER.md` §3.4): the restart from the stick, held while something attached or
//! the way the screen is shared could record it, with Check again and Continue anyway; this
//! computer's maker page. A screen declares: every part is the menu page's blocks.

use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, Shown, Style};
use faraday_port::Text;
use faraday_present::{Present, offer};
use faraday_strings::EN;
use faraday_templates::menu_page::{Body, MenuPageModel, Section};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};

use crate::hold::can_continue;
use crate::update::{held, stick};
use crate::{Model, Msg, Press, Refusal, SCROLL, StarterStart, State};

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

impl Present for StarterStart {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        let mut blocks = vec![Block::Heading(Shown::plain(EN.starter_restart_stick))];
        let holds = held(state, view);
        for h in &holds {
            blocks.push(Block::Lost(CautionModel {
                text: Shown::made(Text::of(&h.words())),
                size: CautionSize::Body,
            }));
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
                stacks: false,
                narrow: Narrow::OneColumn,
                tile_scroll: SCROLL,
            },
        );
        Model { page }
    }
}
