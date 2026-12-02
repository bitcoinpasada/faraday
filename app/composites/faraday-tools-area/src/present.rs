use faraday_calculators::Calculators;
use faraday_kernel::{Line, Refused, Show, Tool, View, Worded};
use faraday_lightning::Lightning;
use faraday_organisms::content::{Block, Content};
use faraday_organisms::nav::{Raise, SearchBarModel};
use faraday_organisms::session_pane::SessionPaneModel;
use faraday_organisms::{Offered, Shown};
use faraday_ots_check::OtsCheck;
use faraday_port::values::Anchor;
use faraday_present::{Present, offer};
use faraday_templates::menu_page::{Body as Sections, Face, Mark, MenuPageModel, Section};
use faraday_templates::panes::{Left, Narrow, Panes, Tile};
use faraday_templates::screen::BarSearch;

use crate::catalog::{TILES, found, groups, tile};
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

/// Every tile by group, or the tiles Find a tool found by group; the line saying nothing matched
/// where it found none.
fn sections<'s>(state: &State, view: &View<'s>, show: &Show<'s>) -> Vec<Section<'s, Press>> {
    let s = show.strings();
    let typed = !state.find().as_str().trim().is_empty();
    let hits = found(s, state.find().as_str());
    if typed && hits.is_empty() {
        return vec![Section {
            label: None,
            body: Sections::Block(Content(vec![Block::Heading(Shown::plain(
                s.catalog_no_tool_matches,
            ))])),
        }];
    }
    groups(s)
        .into_iter()
        .filter_map(|group| {
            let faces: Vec<_> = TILES
                .iter()
                .copied()
                .filter(|&t| tile(s, t).group == group && (!typed || hits.contains(&t)))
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
    /// The Tools page: every flow by group on the menu page, Find a tool in the bar over it.
    fn catalog<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        Model {
            page: MenuPageModel {
                scroll: SCROLL,
                row: Some(BarSearch {
                    field: SearchBarModel {
                        typed: Shown::plain(state.find()),
                        hint: Shown::plain(s.home_search_hint),
                        focused: state.focused(),
                        here: Press::Focus,
                        clear: (Press::Clear, Shown::plain(s.vault_search_clear)),
                        raise: Some(Raise::Level),
                    },
                    ways: None,
                }),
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
                sections: sections(state, view, show),
                above: None,
                results: None,
                details: None,
                on_placed: None,
                glide: None,
                own: None,
            },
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
