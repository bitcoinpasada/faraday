//! What the area presents: the page the frame's navigation shows, each a child's own model, and
//! the Tools destination, the area's own page. The Starter's Transfer and Guide are its own
//! instances (06-roots §3.2).

use faraday_kernel::{FrameSheet, Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, Shown, Style};
use faraday_port::values::Anchor;
use faraday_present::plain_sheet::{PlainPresses, plain_sheet};
use faraday_present::{FlowPress, Present, offer};
use faraday_starter_home::checks::BootLine;
use faraday_strings::EN;
use faraday_templates::menu_page::{Body as Sections, MenuPageModel, Section};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};

use crate::{
    Body, MAKE, Model, Msg, Over, PLAIN, PLAIN_HOLD, PLAIN_SCROLL, Page, Press, Refusal, Starter,
    State, TOOLS, Tool,
};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Refusal::Home(r) => r.words(show),
            Refusal::Install(r) => r.words(show),
            Refusal::Start(r) => r.words(show),
            Refusal::Templates(r) => r.words(show),
            Refusal::Make(r) => r.words(show),
            Refusal::Transfer(r) => r.words(show),
        }
    }
}

impl Refused for Refusal {}

/// The offered press: the one gate decides (04 V11).
fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, Starter>(state, &Msg::Press(press.clone()), press, view)
}

/// What `present` works out for the page the frame's navigation shows.
pub fn body<'s>(state: &'s State, page: Page, view: &View<'s>, show: &Show<'s>) -> Body<'s> {
    match page {
        Page::Install(_) => Body::Install(<faraday_install::Install as Present>::present(
            &state.install,
            view,
            show,
        )),
        Page::Appearance => Body::Appearance(
            <faraday_starter_appearance::StarterAppearance as Present>::present(
                &state.appearance,
                view,
                show,
            ),
        ),
        Page::About => Body::About(
            <faraday_starter_appearance::StarterAppearance as Present>::present(
                &state.appearance,
                view,
                show,
            ),
        ),
        Page::Templates(_) => Body::Templates(
            <faraday_print_templates::PrintTemplates as Present>::present(
                &state.templates,
                view,
                show,
            ),
        ),
        Page::Guide => Body::Guide(<faraday_starter_guide::StarterGuide as Present>::present(
            &state.guide,
            view,
            show,
        )),
        Page::Start => Body::Start(<faraday_starter_start::StarterStart as Present>::present(
            &state.start,
            view,
            show,
        )),
        Page::Tools => Body::Tools(Box::new(tools(state, view))),
        Page::MakeCards => Body::Cards(Box::new(cards(state, view))),
        Page::Make(_) => Body::Make(Box::new(
            <faraday_make_stick::MakeStick as Present>::present(&state.make, view, show),
        )),
        Page::Transfer => Body::Transfer(<faraday_transfer::Transfer as Present>::present(
            &state.transfer,
            view,
            show,
        )),
        // The Demo is its own lock scope, drawn by its own `Nav`.
        Page::Home | Page::Demo => Body::Home(
            <faraday_starter_home::StarterHome as Present>::present(&state.home, view, show),
        ),
    }
}

/// The anchor of the page the frame's navigation shows: the child's own, as [`body`] presents
/// it.
#[must_use]
pub fn anchor(page: Page) -> Anchor {
    match page {
        Page::Install(_) => faraday_install::ANCHORS[0],
        Page::Appearance => faraday_starter_appearance::ANCHORS[0],
        Page::About => faraday_starter_appearance::ANCHORS[1],
        Page::Templates(_) => faraday_print_templates::ANCHORS[0],
        Page::Guide => faraday_starter_guide::ANCHORS[0],
        Page::Start => faraday_starter_start::ANCHORS[0],
        Page::Tools => TOOLS,
        Page::MakeCards => MAKE,
        Page::Make(_) => faraday_make_stick::ANCHORS[0],
        Page::Transfer => faraday_transfer::ANCHORS[0],
        Page::Home | Page::Demo => faraday_starter_home::ANCHORS[0],
    }
}

/// The sheets over the page, each with its anchor, the lowest first: the Restart sheet while the
/// frame's stack holds it, then the Let through sheet, then the guide's reading sheet, then
/// Transfer's: its scan or a file's codes, and the question before a received secret is saved.
pub fn over<'s>(
    state: &'s State,
    sheets: &[FrameSheet],
    view: &View<'s>,
    show: &Show<'s>,
) -> Vec<(Anchor, Over<'s>)> {
    let mut over = Vec::new();
    if sheets.contains(&FrameSheet::Restart)
        && let Some(sheet) = faraday_starter_start::sheet(&state.start, view)
    {
        over.push((faraday_starter_start::ANCHORS[1], Over::Start(sheet)));
    }
    if sheets.contains(&FrameSheet::LetThrough)
        && let Some(sheet) = faraday_starter_start::let_through_sheet(&state.start, view)
    {
        over.push((faraday_starter_start::ANCHORS[2], Over::Start(sheet)));
    }
    // A guide opened from a sheet reads over it: it is the higher of the stack.
    if sheets.contains(&FrameSheet::Guide)
        && let Some(sheet) = faraday_starter_guide::sheet(&state.guide, view)
    {
        over.push((
            faraday_starter_guide::ANCHORS[1],
            Over::Guide(Box::new(sheet)),
        ));
    }
    // Transfer's: the codes of a file sent, or the scan Receive reads by; then the question before
    // a received secret is saved, over the scan, which goes on once it is answered.
    let scan = <faraday_scan::Scan as Present>::present(&state.scan, view, show);
    let at = match &scan {
        faraday_scan::Model::Scan(_) => Some(faraday_scan::ANCHORS[0]),
        faraday_scan::Model::Qr(_) => Some(faraday_scan::ANCHORS[1]),
        faraday_scan::Model::Closed => None,
    };
    if let Some(at) = at {
        over.push((at, Over::Scan(Box::new(scan))));
    }
    if let Some(plain) = state.secrets.plain() {
        let sheet = plain_sheet(
            plain,
            view,
            PlainPresses {
                hold: Press::Secrets(faraday_secrets::Press::Hold),
                cancel: Press::Secrets(faraday_secrets::Press::Cancel),
                vault: None,
                id: PLAIN_HOLD,
                scroll: PLAIN_SCROLL,
            },
        );
        over.push((PLAIN, Over::Secrets(Box::new(sheet))));
    }
    over
}

/// The Make destination (§3.1d): the Faraday stick card, whose button is the primary until a stick
/// is attached, and the Pi card, whose button waits for its image; each card's line says what is
/// attached or found.
fn cards<'s>(state: &State, view: &View<'s>) -> Model<'s> {
    use faraday_make_stick::Making;
    let card = |making: Making, heading: &'static str, open: &'static str, primary: bool| {
        let made = state.make.inner().card(making);
        let style = if primary { Style::Filled } else { Style::Tonal };
        let mut blocks = vec![
            Block::Heading(Shown::plain(heading)),
            Block::Heading(Shown::made(made.line)),
        ];
        // The stick's boot partition against the release (§10.4).
        if let Some(check) = made.boot {
            let line = BootLine::from(check);
            let text = CautionModel {
                text: Shown::plain(line.words()),
                size: CautionSize::Body,
            };
            blocks.push(match line {
                BootLine::Differs => Block::Lost(text),
                BootLine::Matches | BootLine::MatchesSigned => Block::Good(text),
            });
        }
        let mut buttons = vec![faraday_present::button::<Press, Starter>(
            Shown::plain(open),
            style,
            (
                state,
                &Msg::Press(Press::Begin(making)),
                Press::Begin(making),
            ),
            view,
        )];
        if made.check {
            let check = Press::Make(FlowPress::Own(faraday_make_stick::Press::CheckStick));
            buttons.push(faraday_present::button::<Press, Starter>(
                Shown::plain(EN.starter_stick_check),
                Style::Tonal,
                (state, &Msg::from(check.clone()), check),
                view,
            ));
        }
        blocks.push(Block::Buttons(buttons));
        if let Some(why) = made.failure {
            blocks.push(Block::Lost(CautionModel {
                text: Shown::made(faraday_present::system_reason_words(&why, &EN)),
                size: CautionSize::Body,
            }));
        }
        Content(blocks)
    };
    let attached = state.make.inner().card(Making::Stick).ready;
    let page = MenuPageModel::new(
        MAKE,
        2,
        vec![Section {
            label: Some(Shown::plain(EN.starter_nav_make)),
            body: Sections::Cards(vec![
                card(
                    Making::Stick,
                    EN.starter_card_stick,
                    EN.starter_item_make,
                    !attached,
                ),
                card(Making::PiCard, EN.starter_card_pi, EN.starter_row_pi, false),
            ]),
        }],
        Panes {
            left: Left::Session(Mode::Page),
            tile: Tile::Fill,
            narrow: Narrow::OneColumn,
            tile_scroll: MAKE,
        },
    );
    Model { page }
}

/// The Tools destination: Transfer and Blank templates, a card each with its heading and its one
/// button (§3.1d); what each holds is the guide's (`docs/guide/starter-tools.md`).
fn tools<'s>(state: &State, view: &View<'s>) -> Model<'s> {
    let card = |heading: &'static str, open: &'static str, tool: Tool| {
        Content(vec![
            Block::Heading(Shown::plain(heading)),
            Block::Buttons(vec![ButtonModel {
                label: Shown::plain(open),
                style: Style::Tonal,
                offered: gate(state, view, Press::Tool(tool)),
                chosen: false,
                icon: None,
            }]),
        ])
    };
    let cards = vec![
        card(
            EN.starter_row_transfer,
            EN.starter_open_transfer,
            Tool::Transfer,
        ),
        card(
            EN.starter_row_templates,
            EN.starter_open_templates,
            Tool::Templates,
        ),
    ];
    let page = MenuPageModel::new(
        TOOLS,
        2,
        vec![Section {
            label: Some(Shown::plain(EN.starter_nav_tools)),
            body: Sections::Cards(cards),
        }],
        Panes {
            left: Left::Session(Mode::Page),
            tile: Tile::Fill,
            narrow: Narrow::OneColumn,
            tile_scroll: TOOLS,
        },
    );
    Model { page }
}

/// The guide's section the Guide icon on `page`'s bar opens: the step of the Make flow on show
/// (the flow names its own, `StepFlow::guide_part`) and the Start page; none on any other page
/// (`docs/STARTER.md` §3.1d). A lookup.
#[must_use]
pub fn guide_key(state: &State, page: Page) -> Option<&'static str> {
    match page {
        Page::Make(_) => state.make.guide_part(),
        Page::Start => Some("starter-start.steps"),
        _ => None,
    }
}
