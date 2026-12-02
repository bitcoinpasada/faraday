use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::session_pane::SessionPaneModel;
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::ways_in::{WayModel, WaysInModel};
use faraday_organisms::{ButtonModel, ButtonsModel, Look, Offered, Shown, Style};
use faraday_port::values::Anchor;
use faraday_present::{Present, offer};
use faraday_templates::menu_page::{Body as Sections, Face, Mark, MenuPageModel, Section};
use faraday_templates::panes::{Left, Narrow, Panes, Tile};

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
        page: MenuPageModel {
            scroll: SCROLL,
            row: None,
            most_columns: usize::MAX,
            fixed_columns: None,
            bar_still: false,
            panes: Some(Panes {
                left: Left::Session(SessionPaneModel::empty(
                    Shown::plain(s.home_box_heading),
                    Shown::plain(s.session_nothing_loaded),
                    false,
                )),
                tile: Tile::Fill,
                // The stacked arm is not built.
                stacks: false,
                narrow: Narrow::OneColumn,
                tile_scroll: TILE_SCROLL,
            }),
            sections,
            above: None,
            results: None,
            details: None,
            on_placed: None,
            glide: None,
            own: None,
        },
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

/// One form of the backup menu as a way in.
fn way<'s>(show: &Show<'s>, form: Backup) -> WayModel<'s, Press> {
    WayModel {
        label: Shown::plain(form.label(show.strings())),
        look: Look::Secondary,
        press: Press::Form(form),
    }
}

/// The Check a backup menu: the forms `main` lists whose tool is wired, SeedQR and codex32
/// first, the rest under Other forms, and Cancel.
fn backups<'s>(
    state: &State,
    view: &View<'_>,
    show: &Show<'s>,
    menu: Menu,
) -> DialogModel<'s, Press> {
    let s = show.strings();
    let ways = WaysInModel {
        first: Backup::UP_FRONT
            .iter()
            .filter(|f| f.tool().wired())
            .map(|f| way(show, *f))
            .collect(),
        others: Backup::OTHER
            .iter()
            .filter(|f| f.tool().wired())
            .map(|f| way(show, *f))
            .collect(),
        other_label: Shown::plain(s.entry_other_forms),
        other_open: menu == Menu::Other,
        sheet_only: false,
        open_others: Press::Other,
    };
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
