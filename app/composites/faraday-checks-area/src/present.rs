use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, Look, Offered, Shown, Style};
use faraday_port::values::Anchor;
use faraday_present::aids::{Aids, Hands};
use faraday_present::{Present, SessionPress, offer};
use faraday_templates::menu_page::{Body as Sections, Face, Mark, MenuPageModel, Section};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};

use crate::rows::{Backup, groups};
use crate::state::Menu;
use crate::{
    BACKUPS, Body, Checks, Model, Msg, Over, Page, Press, Refusal, SCROLL, State, TILE_SCROLL,
};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::CopySigned => Line::Fixed(s.catalog_copy_a_signed),
            Refusal::SeedChecks(r) => r.words(show),
        }
    }
}

impl Refused for Refusal {}

/// The offered press: the one gate decides (04 V11).
fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, Checks>(state, &Msg::Press(press.clone()), press, view)
}

/// The Check page: every row that is built, by group, on the menu page.
fn check<'s>(state: &State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
    let s = show.strings();
    let sections = groups(s)
        .into_iter()
        .filter_map(|(label, rows)| {
            let faces: Vec<_> = rows
                .into_iter()
                .filter(|row| !matches!(row.press(), Press::Check(tool) if !tool.wired()))
                .map(|row| {
                    let (name, line) = row.words(s);
                    Face {
                        mark: Mark::None,
                        name: Shown::plain(name),
                        line: Shown::plain(line),
                        warn: false,
                        tags: if row.seed() {
                            vec![Shown::plain(s.check_seed)]
                        } else {
                            Vec::new()
                        },
                        offered: gate(state, view, row.press()),
                    }
                })
                .collect();
            (!faces.is_empty()).then(|| Section {
                label: Some(Shown::plain(label)),
                body: Sections::Tiles(faces),
            })
        })
        .collect();
    Model {
        page: MenuPageModel::new(
            SCROLL,
            usize::MAX,
            sections,
            Panes {
                left: Left::Session(Mode::Page),
                tile: Tile::Fill,
                // Under This session's card where it fits, until a page has stood side by
                // side since Home (the frame's `stand_apart`).
                stacks: true,
                narrow: Narrow::OneColumn,
                tile_scroll: TILE_SCROLL,
            },
        )
        .with_search(None)
        .with_on_placed((SCROLL, |l| Press::Session(SessionPress::Placed(l)))),
    }
}

/// What `present` works out for the page the frame's navigation shows.
pub fn body<'s>(state: &'s State, page: Page, view: &View<'s>, show: &Show<'s>) -> Body<'s> {
    let seed =
        || <faraday_seed_checks::SeedChecks as Present>::present(&state.seed_checks, view, show);
    match page {
        Page::Check => Body::Check(Box::new(check(state, view, show))),
        Page::SeedCheck => Body::SeedCheck(Box::new(seed())),
        Page::MultisigCheck => Body::MultisigCheck(Box::new(seed())),
    }
}

/// The Check a backup menu: the ways of Check's backup opener whose tool is wired, SeedQR and
/// codex32 first, the rest under Other forms, and Cancel.
fn backups<'s>(
    state: &State,
    view: &View<'_>,
    show: &Show<'s>,
    menu: Menu,
) -> DialogModel<'s, Press> {
    let s = show.strings();
    let ways = faraday_present::ways_model(&faraday_present::Ways {
        opening: faraday_ways_in::Opening::CheckBackup,
        to: Press::Ways,
        drawn: |w| Backup::of(w).is_some_and(|f| f.tool().wired()),
        chosen: None,
        open: menu == Menu::Other,
        look: Look::Secondary,
    });
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(vec![
                Block::Headline(Shown::plain(s.catalog_check_a_backup)),
                Block::Part(Organism::WaysIn(ways)),
            ]),
            foot: ButtonsModel::row(vec![ButtonModel {
                label: Shown::plain(s.vault_cancel),
                style: Style::Text,
                offered: gate(state, view, Press::Cancel),
                chosen: false,
                icon: None,
            }]),
            beside: Some(Press::Cancel),
            close: faraday_organisms::Close::Press(Press::Cancel),
            scroll: BACKUPS,
        },
        want: 0.0,
    }
}

/// The sheets over the page, each with its anchor, the lowest first: the backup menu while it is
/// open.
pub fn over<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Vec<(Anchor, Over<'s>)> {
    match state.menu() {
        Menu::Shut => Vec::new(),
        menu => vec![(
            BACKUPS,
            Over::Backups(Box::new(backups(state, view, show, menu))),
        )],
    }
}

impl<'s> Hands<'s, Press> for Body<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            // The Check page is the area's own menu page, no feature's.
            Body::Check(m) => Aids::of_no_page(&m.page),
            Body::SeedCheck(m) | Body::MultisigCheck(m) => {
                <faraday_seed_checks::SeedChecks as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::SeedChecks)
            }
        }
    }
}

impl<'s> Hands<'s, Press> for Over<'s> {
    fn aids(&self, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            // Check a backup's forms are a dialog of the area's own.
            Over::Backups(dialog) => Aids::of_no_page(&**dialog),
        }
    }
}
