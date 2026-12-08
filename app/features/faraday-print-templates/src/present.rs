//! Blank templates (`docs/STARTER.md` §3.8): the choices as segmented rows, the places with Fewer
//! and More, then Print and Save the PDF. A screen declares: every part is the menu page's
//! blocks.

use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, Offered, SegmentedRowModel, Segments, Shown, Style,
};
use faraday_port::Text;
use faraday_present::{Present, offer};
use faraday_strings::EN;
use faraday_templates::menu_page::{Body, MenuPageModel, Section};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};

use crate::{CopyOnto, Model, Msg, Press, PrintTemplates, Refusal, SCROLL, State};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        Line::Fixed(match self {
            Refusal::Busy => EN.starter_tpl_busy,
            Refusal::Bounds => EN.starter_tpl_bounds,
        })
    }
}

impl Refused for Refusal {}

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, PrintTemplates>(state, &Msg::Press(press.clone()), press, view)
}

fn segmented<'s>(
    label: &'static str,
    items: Vec<(Shown<'s>, Press)>,
    chosen: Option<usize>,
) -> Block<'s, Press> {
    Block::Segmented(SegmentedRowModel {
        label: Some(Shown::plain(label)),
        segments: Segments { items, chosen },
        label_beside: true,
        dim: false,
    })
}

impl Present for PrintTemplates {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        let button = |label: &'static str, style: Style, press: Press| ButtonModel {
            label: Shown::plain(label),
            style,
            offered: gate(state, view, press),
            chosen: false,
            icon: None,
        };
        let copies = [
            (EN.starter_tpl_words, CopyOnto::Words),
            (EN.starter_tpl_seedqr, CopyOnto::SeedQr),
            (EN.starter_tpl_both, CopyOnto::Both),
        ];
        let mut blocks = vec![
            Block::Heading(Shown::plain(EN.starter_row_templates)),
            segmented(
                EN.starter_tpl_words,
                vec![
                    (Shown::plain("12"), Press::Words(12)),
                    (Shown::plain("24"), Press::Words(24)),
                ],
                Some(usize::from(state.words == 24)),
            ),
            segmented(
                EN.starter_tpl_copy,
                copies
                    .iter()
                    .map(|&(name, c)| (Shown::plain(name), Press::Copy(c)))
                    .collect(),
                copies.iter().position(|&(_, c)| c == state.copy),
            ),
            Block::Fact {
                label: Shown::plain(EN.starter_tpl_places),
                value: Shown::made(Text::of(&state.places.to_string())),
                mono: false,
            },
            Block::Buttons(vec![
                button(EN.starter_tpl_fewer, Style::Outlined, Press::Fewer),
                button(EN.starter_tpl_more, Style::Outlined, Press::More),
            ]),
            Block::Buttons(vec![
                button(EN.starter_tpl_print, Style::Filled, Press::Print),
                button(EN.starter_tpl_save, Style::Tonal, Press::Save),
            ]),
        ];
        if let Some(path) = &state.saved {
            blocks.push(Block::Good(CautionModel {
                text: Shown::made(Text::fill(EN.starter_tpl_saved, &[path.as_str()])),
                size: CautionSize::Body,
            }));
        }
        if state.failed {
            blocks.push(Block::Lost(CautionModel {
                text: Shown::plain(EN.starter_tpl_not_saved),
                size: CautionSize::Body,
            }));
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
                stacks: false,
                narrow: Narrow::OneColumn,
                tile_scroll: SCROLL,
            },
        );
        Model { page }
    }
}
