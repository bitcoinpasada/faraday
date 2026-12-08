//! The Guide destination (`docs/STARTER.md` §3.1d, §3.6): the Starter's own page, its guide pages
//! in the guide's order as rows, each opening its page; a page open shows its sections with
//! Close at its foot. A screen declares: rows, headings, paragraphs and the button are the menu
//! page's blocks.

use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{BODY_M, ButtonModel, FlowText, Offered, RowModel, Shown, Style};
use faraday_present::{Present, offer};
use faraday_strings::EN;
use faraday_templates::menu_page::{Body, MenuPageModel, Section};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};

use crate::{Model, Msg, PLACES, Press, Refusal, SCROLL, StarterGuide, State};

/// The offered press: the one gate decides (04 V11).
fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, StarterGuide>(state, &Msg::Press(press.clone()), press, view)
}

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused for Refusal {}

impl Present for StarterGuide {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        let open = state
            .open
            .as_ref()
            .and_then(|place| faraday_guide::guide_page(place.as_str()));
        let sections = match open {
            Some(page) => page_sections(state, view, page),
            None => vec![list(state, view)],
        };
        let page = MenuPageModel::new(
            SCROLL,
            1,
            sections,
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

/// The Starter's guide pages, each a row with its title and its lead's first words.
fn list<'s>(state: &State, view: &View<'_>) -> Section<'s, Press> {
    let rows = PLACES
        .iter()
        .enumerate()
        .filter_map(|(i, place)| {
            let page = faraday_guide::guide_page(place)?;
            Some(RowModel {
                headline: Shown::plain(page.title.as_str()),
                supporting: Shown::plain(""),
                trailing: None,
                offered: gate(state, view, Press::Open(u8::try_from(i).ok()?)),
                chosen: false,
                whole: false,
                chevron: true,
            })
        })
        .collect();
    Section {
        label: Some(Shown::plain(EN.starter_guide_head_starter)),
        body: Body::Block(Content(vec![Block::Rows(rows)])),
    }
}

/// A guide page: its title, each section's heading and paragraphs, bold runs kept, then Close.
fn page_sections<'s>(
    state: &State,
    view: &View<'_>,
    page: &'static faraday_guide::GuidePage,
) -> Vec<Section<'s, Press>> {
    let mut blocks = vec![Block::Headline(Shown::plain(page.title.as_str()))];
    for (i, section) in page.sections.iter().enumerate() {
        if i > 0 {
            blocks.push(Block::Heading(Shown::plain(section.heading.as_str())));
        }
        for para in &section.paragraphs {
            blocks.push(Block::Para(FlowText {
                runs: para
                    .iter()
                    .map(|span| (Shown::plain(span.text.as_str()), span.bold))
                    .collect(),
                role: BODY_M,
            }));
        }
    }
    blocks.push(Block::Buttons(vec![ButtonModel {
        label: Shown::plain(EN.guide_close),
        style: Style::Outlined,
        offered: gate(state, view, Press::Close),
        chosen: false,
        icon: None,
    }]));
    vec![Section {
        label: None,
        body: Body::Block(Content(blocks)),
    }]
}
