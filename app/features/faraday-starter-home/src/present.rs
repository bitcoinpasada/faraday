//! Home (`docs/STARTER.md` §3.1): the This computer card with its checks and the screen's one
//! primary button, the checklist, the other cards, and the Settings group. A screen declares:
//! every part is a template's or a component's (`menu_page`, rows, cautions, buttons, faces).

use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    BODY_M, ButtonModel, CautionModel, CautionSize, FlowText, Icon, Offered, Paint, Role, RowModel,
    Shown, Style,
};
use faraday_port::Text;
use faraday_present::{Present, offer};
use faraday_strings::EN;
use faraday_templates::menu_page::{Body, Face, Mark, MenuPageModel, Section};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};

use crate::checks::{Card, Facts, Item as Listed, Summary, Tone};
use crate::update::facts;
use crate::{Item, Model, Msg, Press, Refusal, SCROLL, StarterHome, State, TILE_SCROLL, build};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        Line::Fixed(match self {
            Refusal::Held => EN.starter_held_refused,
            Refusal::RescueFirst => EN.starter_rescue_first,
        })
    }
}

impl Refused for Refusal {}

/// The offered press: the one gate decides (04 V11).
fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, StarterHome>(state, &Msg::Press(press.clone()), press, view)
}

fn para<'s>(text: Shown<'s>) -> Block<'s, Press> {
    Block::Para(FlowText {
        runs: vec![(text, false)],
        role: BODY_M,
    })
}

fn button<'s>(label: Shown<'s>, style: Style, offered: Offered<Press>) -> ButtonModel<'s, Press> {
    ButtonModel {
        label,
        style,
        offered,
        chosen: false,
        icon: None,
    }
}

fn paint(tone: Tone) -> Paint {
    match tone {
        Tone::Good => Role::Ok.paint(),
        Tone::Step => Role::Warning.paint(),
        Tone::Bad => Role::Error.paint(),
    }
}

impl Present for StarterHome {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        let mut sections = vec![computer(state, view)];
        if let Some(f) = facts(state, view) {
            sections.push(checklist(state, view, &f));
        }
        let cards = cards(state, view);
        if !cards.is_empty() {
            sections.push(Section {
                label: None,
                body: Body::Cards(cards),
            });
        }
        sections.push(settings(state, view));
        let page = MenuPageModel::new(
            SCROLL,
            2,
            sections,
            Panes {
                left: Left::Session(Mode::Page),
                tile: Tile::Fill,
                stacks: false,
                narrow: Narrow::OneColumn,
                tile_scroll: TILE_SCROLL,
            },
        );
        Model { page }
    }
}

/// The This computer card: maker and model, the summary line over its checks, what holds the
/// restart, a wireless receiver's line, another encryption product's line, and the card's one
/// primary button. Before the computer is read, its name alone and Make a Faraday stick.
fn computer<'s>(state: &State, view: &View<'s>) -> Section<'s, Press> {
    let mut blocks = Vec::new();
    let Some(f) = facts(state, view) else {
        blocks.push(Block::Heading(Shown::plain(EN.starter_computer_unknown)));
        blocks.push(Block::Buttons(vec![button(
            Shown::plain(EN.starter_item_make),
            Style::Filled,
            gate(state, view, Press::Card),
        )]));
        return Section {
            label: Some(Shown::plain(EN.starter_computer)),
            body: Body::Block(Content(blocks)),
        };
    };
    let c = f.computer;
    let name = format!("{} {}", c.maker.as_str(), c.model.as_str());
    let name = name.trim();
    blocks.push(Block::Heading(if name.is_empty() {
        Shown::plain(EN.starter_computer_unknown)
    } else {
        Shown::made(Text::of(name))
    }));
    blocks.push(Block::Headline(Shown::plain(match f.summary() {
        Summary::Can => EN.starter_check_can,
        Summary::CanWithoutCamera => EN.starter_check_can_no_camera,
        Summary::Cannot => EN.starter_check_cannot,
    })));
    blocks.push(Block::Rows(
        f.checks()
            .into_iter()
            .map(|check| RowModel {
                headline: Shown::plain(check.label),
                supporting: Shown::plain(""),
                trailing: Some((Shown::made(check.value), paint(check.tone))),
                offered: Offered::No,
                chosen: false,
                whole: false,
                chevron: false,
            })
            .collect(),
    ));
    for line in f.hold_lines() {
        blocks.push(Block::Lost(CautionModel {
            text: Shown::made(line),
            size: CautionSize::Body,
        }));
    }
    if let Some(line) = f.receiver_line() {
        blocks.push(Block::Caution(CautionModel {
            text: Shown::plain(line),
            size: CautionSize::Body,
        }));
    }
    let card = f.card();
    if card == Card::Rescue
        && let Some(other) = &view.facts.system.other_encryption
    {
        blocks.push(para(Shown::made(Text::fill(
            EN.starter_other_found,
            &[other.as_str()],
        ))));
    }
    let label = match card {
        Card::Make => EN.starter_item_make,
        Card::Rescue => EN.starter_other_confirm,
        Card::Firmware => EN.starter_restart,
        Card::Stick => EN.starter_restart_stick,
    };
    let mut buttons = vec![button(
        Shown::plain(label),
        Style::Filled,
        gate(state, view, Press::Card),
    )];
    // Another encryption product not yet confirmed closes the restart: Restart into the BIOS
    // shows beside the confirmation, taking no press until it is given (§3.1).
    if card == Card::Rescue {
        buttons.push(button(
            Shown::plain(EN.starter_restart),
            Style::Outlined,
            Offered::No,
        ));
    }
    blocks.push(Block::Buttons(buttons));
    Section {
        label: Some(Shown::plain(EN.starter_computer)),
        body: Body::Block(Content(blocks)),
    }
}

/// The checklist, read live: each item with its state, the next step marked, a press opening
/// it. Items that do not apply are not listed.
fn checklist<'s>(state: &State, view: &View<'s>, f: &Facts<'_>) -> Section<'s, Press> {
    let next = f.next_step();
    let rows = f
        .checklist()
        .into_iter()
        .map(|row| {
            let (headline, item) = match row.item {
                Listed::MakeStick => (EN.starter_item_make, Item::MakeStick),
                Listed::Start => (EN.starter_item_start, Item::Start),
                Listed::SecureBootOn => (EN.starter_item_secure_boot, Item::SecureBootOn),
            };
            RowModel {
                headline: Shown::plain(headline),
                supporting: Shown::made(row.state),
                trailing: row
                    .done
                    .then(|| (Shown::plain(EN.starter_item_done), Role::Ok.paint())),
                offered: gate(state, view, Press::Item(item)),
                chosen: next == Some(row.item),
                whole: false,
                chevron: true,
            }
        })
        .collect();
    Section {
        label: Some(Shown::plain(EN.starter_checklist)),
        body: Body::Block(Content(vec![Block::Rows(rows)])),
    }
}

/// The other cards: Faraday Demo, Update the installed Faraday while this copy is newer than the
/// installed one, and the boot entry while it is there (§3.1, §3.1c).
fn cards<'s>(state: &State, view: &View<'s>) -> Vec<Content<'s, Press>> {
    let system = &view.facts.system;
    let mut cards = vec![Content(vec![
        Block::Heading(Shown::plain(EN.starter_card_desktop)),
        para(Shown::made(Text::fill(
            EN.starter_card_version,
            &[&build::label()],
        ))),
        Block::Buttons(vec![button(
            Shown::plain(EN.starter_row_desktop),
            Style::Outlined,
            gate(state, view, Press::Demo),
        )]),
    ])];
    if let Some(installed) = &system.installed {
        let older = faraday_paper::build::version_number(installed.version.as_str());
        if build::number().is_some_and(|this| older.is_some_and(|old| this > old)) {
            cards.push(Content(vec![
                Block::Heading(Shown::plain(EN.starter_row_update)),
                para(Shown::made(Text::fill(
                    EN.starter_card_update_line,
                    &[installed.version.as_str(), &build::label()],
                ))),
                Block::Buttons(vec![button(
                    Shown::plain(EN.starter_bar_update),
                    Style::Outlined,
                    gate(state, view, Press::Update),
                )]),
            ]));
        }
    }
    if system.boot_entry == Some(true) {
        cards.push(Content(vec![
            Block::Heading(Shown::plain(EN.starter_card_entry)),
            para(Shown::plain(EN.starter_remove_entry_sub)),
            Block::Buttons(vec![button(
                Shown::plain(EN.starter_remove_entry),
                Style::Outlined,
                gate(state, view, Press::RemoveEntry),
            )]),
        ]));
    }
    cards
}

/// Home's Settings group: Appearance and About, reached from Home only (§3.1d).
fn settings<'s>(state: &State, view: &View<'s>) -> Section<'s, Press> {
    let face = |icon: Icon, name: &'static str, line: &'static str, press: Press| Face {
        mark: Mark::Beside(icon.into()),
        name: Shown::plain(name),
        line: Shown::plain(line),
        warn: false,
        tags: Vec::new(),
        offered: gate(state, view, press),
    };
    Section {
        label: Some(Shown::plain(EN.starter_group_settings)),
        body: Body::Tiles(vec![
            face(
                Icon::Eye,
                EN.starter_row_appearance,
                EN.starter_row_appearance_sub,
                Press::Appearance,
            ),
            face(
                Icon::Info,
                EN.starter_row_about,
                EN.starter_row_about_sub,
                Press::About,
            ),
        ]),
    }
}
