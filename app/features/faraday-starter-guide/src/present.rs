//! The Guide destination (`docs/STARTER.md` §3.1d, §3.6): the Starter's own page, its guide pages
//! and the guides to starting a computer from the stick as rows, each opening the reading sheet;
//! and that sheet, one guide's text at a time. A screen declares: rows, headings and the sheet's
//! text are the templates' and components' blocks.

use faraday_guide::{GuidePage, Page as StartPage};
use faraday_kernel::{Show, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::guide::{
    self, GuideBlockModel, GuideBody, GuideSection, GuideSheetModel, SheetBody,
};
use faraday_organisms::{ButtonModel, Close, FlowText, Offered, RowModel, Shown, Style};
use faraday_port::Text;
use faraday_port::system::Os;
use faraday_present::{Present, how_view, offer};
use faraday_strings::EN;
use faraday_templates::menu_page::{Body, MenuPageModel, Section};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};

use crate::{
    HOW, HOW_ID, Model, Msg, PLACES, Press, READING, Reading, SCROLL, SheetModel, StarterGuide,
    State, TARGET, how_blocks, reading,
};

/// The offered press: the one gate decides (04 V11).
fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, StarterGuide>(state, &Msg::Press(press.clone()), press, view)
}

impl Present for StarterGuide {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        let page = MenuPageModel::new(
            SCROLL,
            1,
            vec![starter_pages(state, view), start_guides(state, view)],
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

/// A row that opens the reading sheet at `id`.
fn row<'s>(state: &State, view: &View<'_>, title: &'static str, id: &str) -> RowModel<'s, Press> {
    RowModel::opens(
        Shown::plain(title),
        Shown::plain(""),
        gate(state, view, Press::Read(Text::of(id))),
    )
}

/// The Starter's guide pages, each a row with its title, after the Cryptography row.
fn starter_pages<'s>(state: &State, view: &View<'_>) -> Section<'s, Press> {
    let pages = PLACES.iter().filter_map(|place| {
        let page = faraday_guide::guide_page(place)?;
        Some(row(state, view, page.title.as_str(), place))
    });
    let rows = std::iter::once(row(state, view, EN.starter_how_title, HOW_ID))
        .chain(pages)
        .collect();
    Section {
        label: Some(Shown::plain(EN.starter_guide_head_starter)),
        body: Body::Block(Content(vec![Block::Rows(rows)])),
    }
}

/// The id of this computer's own maker page, where it has one and the page is written.
fn maker_page(view: &View<'_>) -> Option<&'static str> {
    let c = view.facts.system.computer.as_ref()?;
    let general = match c.os {
        Os::Windows => "windows",
        Os::Linux => "linux",
    };
    let id = faraday_guide::guide_id(
        c.maker.as_str(),
        c.family.as_str(),
        c.model.as_str(),
        general,
    );
    (id != general && faraday_guide::start::page(id).is_some()).then_some(id)
}

/// A start guide's title in the list: its page's own for a maker page, else the Starter's words
/// for it.
fn title_of(id: &str, page: &StartPage) -> &'static str {
    match id {
        "windows" => EN.starter_start_windows,
        "linux" => EN.starter_start_linux,
        "not-starting" => EN.starter_start_no_start,
        "replace-faraday" => EN.starter_start_keep_data,
        "secure-boot-bitlocker" => EN.starter_start_secure_boot_bitlocker,
        "screens-that-record" => EN.starter_start_screens,
        "boot-entry" => EN.starter_start_boot_entry,
        "what-else-runs" => EN.starter_start_what_else_runs,
        _ => page.title,
    }
}

/// The guides to starting a computer from the stick: this computer's maker page first where there
/// is one, then every guide that is written.
fn start_guides<'s>(state: &State, view: &View<'_>) -> Section<'s, Press> {
    let rows = maker_page(view)
        .into_iter()
        .chain(faraday_guide::start::BOOT)
        .filter_map(|id| {
            let page = faraday_guide::start::page(id)?;
            Some(row(state, view, title_of(id, page), id))
        })
        .collect();
    Section {
        label: Some(Shown::plain(EN.starter_guide_head_start)),
        body: Body::Block(Content(vec![Block::Rows(rows)])),
    }
}

/// A paragraph of the guide: its bold runs kept. A start guide's step keeps its number, in bold,
/// before its text.
fn paragraph(spans: Vec<(Shown<'static>, bool)>, look: &guide::GuideLook) -> FlowText<'static> {
    FlowText {
        runs: spans,
        role: look.body,
    }
}

/// A Starter guide page's sections as the sheet sets them: the lead has no heading.
fn place_sections(
    page: &'static GuidePage,
    look: &guide::GuideLook,
    to: &str,
) -> Vec<GuideSection<'static>> {
    page.sections
        .iter()
        .map(|section| GuideSection {
            heading: if section.key == page.place {
                Shown::plain("")
            } else {
                Shown::plain(section.heading.as_str())
            },
            paragraphs: section
                .paragraphs
                .iter()
                .map(|para| {
                    paragraph(
                        para.iter()
                            .map(|span| (Shown::plain(span.text.as_str()), span.bold))
                            .collect(),
                        look,
                    )
                })
                .collect(),
            target: section.key == to,
        })
        .collect()
}

/// A start guide's sections: a step's number leads its text in bold.
fn start_sections(page: &'static StartPage, look: &guide::GuideLook) -> Vec<GuideSection<'static>> {
    // The sheet's first section is the lead, drawn without a heading: a start guide has every
    // heading, its first too, so an empty lead stands before them.
    let lead = GuideSection {
        heading: Shown::plain(""),
        paragraphs: Vec::new(),
        target: false,
    };
    std::iter::once(lead)
        .chain(page.sections.iter().map(|section| {
            GuideSection {
                heading: Shown::plain(section.heading),
                paragraphs: section
                    .paragraphs
                    .iter()
                    .map(|para| match faraday_guide::step(para) {
                        Some((n, text)) => paragraph(
                            vec![
                                (Shown::made(Text::of(&format!("{n}. "))), true),
                                (Shown::plain(text), false),
                            ],
                            look,
                        ),
                        None => paragraph(vec![(Shown::plain(*para), false)], look),
                    })
                    .collect(),
                target: false,
            }
        }))
        .collect()
}

/// The reading sheet over the page: the guide open, its title pinned and Done at its foot; none
/// while no guide is open.
#[must_use]
pub fn sheet<'s>(state: &'s State, view: &View<'s>) -> Option<SheetModel<'s>> {
    let open = state.open.as_ref()?;
    let (look, head) = guide::sheet_look();
    let (title, done_label, body) = match reading(open.as_str())? {
        Reading::How => (
            EN.starter_how_title,
            EN.starter_how_close,
            SheetBody::How(how_view::how_body(
                &how_blocks(),
                env!("CARGO_PKG_VERSION"),
                &EN,
                false,
                HOW,
            )),
        ),
        Reading::Start(page) => (
            page.title,
            EN.starter_done,
            page_body(start_sections(page, &look)),
        ),
        Reading::Place(page) => (
            page.title.as_str(),
            EN.starter_done,
            page_body(place_sections(page, &look, open.as_str())),
        ),
    };
    let done = ButtonModel {
        label: Shown::plain(done_label),
        style: Style::Tonal,
        offered: gate(state, view, Press::Close),
        chosen: false,
        icon: None,
    };
    Some(SheetModel {
        guide: GuideSheetModel {
            held: false,
            searching: false,
            tabs: None,
            title: Some(Shown::plain(title)),
            head,
            body,
            contents: None,
            done: Some(done),
            beside: Some(Press::Close),
            close: Close::Press(Press::Close),
            scroll: READING,
            target: Some(TARGET),
        },
    })
}

/// The sheet's body for a guide's sections.
fn page_body(sections: Vec<GuideSection<'static>>,
) -> SheetBody<'static, Press> {
    SheetBody::Page(GuideBlockModel {
        look: guide::sheet_look().0,
        body: GuideBody::Page(guide::GuidePage {
            sections,
            words: None,
        }),
    })
}
