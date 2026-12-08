use faraday_calculators::Calculators;
use faraday_kernel::{Line, Refused, Show, Tool, View, Worded};
use faraday_lightning::Lightning;
use faraday_organisms::{Offered, Shown};
use faraday_ots_check::OtsCheck;
use faraday_port::values::Anchor;
use faraday_present::aids::{Aids, Hands};
use faraday_present::{Present, SessionPress, offer};
use faraday_templates::menu_page::{Body as Sections, Face, Mark, MenuPageModel, Section};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};

use crate::catalog::{drawn, groups, tile};
use crate::needs::{Need, need};
use crate::{Body, Model, Msg, Over, Page, Press, Refusal, SCROLL, State, TILE_SCROLL, Tools};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::NoWallet => Line::Fixed(s.catalog_load_a_wallet),
            Refusal::Practice => Line::Fixed(s.practice_refused),
            Refusal::NoSingleKey => Line::Fixed(s.catalog_needs_a_single),
            Refusal::WaitsBackup => Line::Fixed(s.message_waits_backup),
            Refusal::CopySigned => Line::Fixed(s.catalog_copy_a_signed),
            Refusal::Calculators(r) => r.words(show),
            Refusal::Lightning(r) => r.words(show),
            Refusal::OtsCheck(r) => r.words(show),
        }
    }
}

impl Refused for Refusal {}

/// What a tile says in place of its line while it needs something first.
fn need_line(need: Need, show: &Show<'_>) -> &'static str {
    let s = show.strings();
    match need {
        Need::NoWallet => s.catalog_load_a_wallet,
        Need::Practice => s.practice_refused,
        Need::NoSingleKey => s.catalog_needs_a_single,
        Need::WaitsBackup => s.message_waits_backup,
        Need::CopySigned => s.catalog_copy_a_signed,
        Need::MakeVault => s.catalog_make_a_vault,
        Need::UnlockVault => s.catalog_unlock_a_vault,
    }
}

/// The offered press: the one gate decides (04 V11).
fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, Tools>(state, &Msg::Press(press.clone()), press, view)
}

/// A tile as the page draws it: its name, its line or what it needs first, and its press.
fn face<'s>(state: &State, view: &View<'s>, show: &Show<'s>, tool: Tool) -> Face<'s, Press> {
    let def = tile(show.strings(), tool);
    let need = need(tool, view);
    Face {
        mark: Mark::None,
        name: Shown::plain(def.name),
        line: Shown::plain(need.map_or(def.line, |n| need_line(n, show))),
        warn: need.is_some(),
        tags: Vec::new(),
        offered: gate(state, view, Press::Catalog(tool)),
    }
}

/// Every tile by group; the one search's results replace them while words are typed.
fn sections<'s>(state: &State, view: &View<'s>, show: &Show<'s>) -> Vec<Section<'s, Press>> {
    let s = show.strings();
    groups(s)
        .into_iter()
        .filter_map(|group| {
            let faces: Vec<_> = drawn()
                .filter(|&t| tile(s, t).group == group)
                .map(|t| face(state, view, show, t))
                .collect();
            (!faces.is_empty()).then(|| Section {
                label: Some(Shown::plain(group)),
                body: Sections::Tiles(faces),
            })
        })
        .collect()
}

impl Tools {
    /// The Tools page: every flow by group on the menu page, the one search over it.
    fn catalog<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        Model {
            page: MenuPageModel::new(
                SCROLL,
                usize::MAX,
                sections(state, view, show),
                Panes {
                    left: Left::Session(Mode::Page),
                    tile: Tile::Fill,
                    // Under This session's card where it fits, until a page has stood side
                    // by side since Home (the frame's `stand_apart`).
                    stacks: true,
                    narrow: Narrow::OneColumn,
                    tile_scroll: TILE_SCROLL,
                },
            )
            .with_search(None)
            .with_on_placed((SCROLL, |l| Press::Session(SessionPress::Placed(l)))),
        }
    }
}

/// What `present` works out for the page the frame's navigation shows: the catalog, or the child
/// that owns the page.
pub fn body<'s>(state: &'s State, page: Page, view: &View<'s>, show: &Show<'s>) -> Body<'s> {
    match page {
        Page::Catalog => Body::Catalog(Box::new(Tools::catalog(state, view, show))),
        Page::Tools => Body::Tools(Box::new(Calculators::present(
            &state.calculators,
            view,
            show,
        ))),
        Page::Lightning => Body::Lightning(Lightning::present(&state.lightning, view, show)),
        Page::Invoice => Body::Invoice(Lightning::present(&state.lightning, view, show)),
        Page::OtsCheck => Body::OtsCheck(Box::new(OtsCheck::present(&state.ots_check, view, show))),
    }
}

/// The sheets over the page, each with its anchor, the lowest first: none.
pub fn over<'s>(_state: &'s State, _view: &View<'s>, _show: &Show<'s>) -> Vec<(Anchor, Over<'s>)> {
    Vec::new()
}

impl<'s> Hands<'s, Press> for Body<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            // The catalog is the area's own menu page, no feature's.
            Body::Catalog(m) => Aids::of_no_page(&m.page),
            Body::Tools(m) => {
                <faraday_calculators::Calculators as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::Calculators)
            }
            Body::Lightning(m) | Body::Invoice(m) => {
                <faraday_lightning::Lightning as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::Lightning)
            }
            Body::OtsCheck(m) => {
                <faraday_ots_check::OtsCheck as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::OtsCheck)
            }
        }
    }
}

impl<'s> Hands<'s, Press> for Over<'s> {
    fn aids(&self, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Over::None(never, _) => match *never {},
        }
    }
}
