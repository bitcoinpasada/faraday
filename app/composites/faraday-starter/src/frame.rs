//! The Starter's frame, filled once (04 §12.6, K22; `docs/STARTER.md` §3.1d): the navigation rail
//! or bar with its destinations, the top app bar with the install action, the ⋮ with what is not
//! a destination, and the window's close on Linux. The product declares the page shown, the page
//! behind it and whether the ⋮ is open, and how a press of the composite reaches its root; it
//! builds none of these parts itself.

use faraday_kernel::{Show, View};
use faraday_organisms::menu::MenuLine;
use faraday_organisms::nav::{BarTool, HeadModel, More};
use faraday_organisms::{Icon, NameSuffix, Offered, Pressed, Shown};
use faraday_port::Text;
use faraday_port::system::Os;
use faraday_strings::Strings;
use faraday_templates::screen::{Destination, FrameModel};

use crate::state::built;
use crate::{Page, Press};

/// What the product declares of the frame: the page shown, the page Back leads to, and whether
/// the ⋮'s menu is up.
#[derive(Clone, Copy)]
pub struct Fill {
    /// The page the frame's navigation shows.
    pub shown: Page,
    /// The page Back goes to, if there is one.
    pub behind: Option<Page>,
    /// The frame's sheet stack holds the ⋮'s menu.
    pub menu: bool,
    /// The guide's section the Guide icon on the bar opens, on a page that offers it
    /// ([`crate::guide_key`]).
    pub guide: Option<&'static str>,
}

/// The four places the rail or the bar goes to, in order (§3.1d): Home, Make while it is built,
/// Tools and Guide. A page that is one of them lights it; a task page lights none.
fn destinations() -> impl Iterator<Item = Page> {
    [
        Some(Page::Home),
        built::MAKE.then_some(Page::MakeCards),
        Some(Page::Tools),
        Some(Page::Guide),
    ]
    .into_iter()
    .flatten()
}

/// Whether `page` is one of the destinations' own pages.
fn is_destination(page: Page) -> bool {
    destinations().any(|d| d == page)
}

/// The icon of a destination.
fn icon(page: Page) -> Icon {
    match page {
        Page::Make(_) | Page::MakeCards => Icon::Drive,
        Page::Tools => Icon::Qr,
        Page::Guide => Icon::Help,
        _ => Icon::House,
    }
}

/// A page's name, as its bar says it and as the way back to it says it.
#[must_use]
pub fn name(page: Page, s: &'static Strings) -> &'static str {
    match page {
        Page::Home => s.starter_home,
        Page::Make(_) | Page::MakeCards => s.starter_nav_make,
        Page::Start => s.starter_item_start,
        Page::Tools => s.starter_nav_tools,
        Page::Templates(_) => s.starter_row_templates,
        Page::Guide => s.starter_row_guide,
        Page::Install(_) => s.starter_row_install,
        Page::Appearance => s.starter_row_appearance,
        Page::About => s.starter_row_about,
        Page::Transfer => s.starter_row_transfer,
        Page::Demo => s.starter_card_desktop,
    }
}

/// Whether the Linux Starter draws its own close (F266): the desktop there may draw no title bar,
/// and where it does the two close alike. Never where the computer is Windows or not yet read.
#[must_use]
pub fn close_offered(view: &View<'_>) -> bool {
    view.facts
        .system
        .computer
        .as_ref()
        .is_some_and(|c| c.os == Os::Linux)
}

/// The rows of the ⋮: what is not a destination and not a row of Home's Settings (§3.1d).
fn menu_rows<'s, R: Pressed>(
    view: &View<'_>,
    s: &'static Strings,
    lift: impl Fn(Press) -> R,
) -> Vec<MenuLine<'s, R>> {
    let mut rows = Vec::new();
    if view.facts.system.installed.is_some() {
        rows.push(MenuLine::Item(
            Shown::plain(s.starter_uninstall),
            Offered::Yes(lift(Press::Uninstall)),
            false,
        ));
    }
    if faraday_starter_home::build::entry_offered(view) {
        rows.push(MenuLine::Item(
            Shown::plain(s.starter_remove_entry),
            Offered::Yes(lift(Press::RemoveEntry)),
            false,
        ));
    }
    rows
}

/// The install action the bar carries on a destination (§3.5): Install while nothing is
/// installed, Update while the running copy is newer. One icon tool, which the bar folds into the
/// ⋮ as a row where it has no room.
fn install_tool<'s, R: Pressed>(
    view: &View<'_>,
    s: &'static Strings,
    lift: impl Fn(Press) -> R,
) -> Option<BarTool<'s, R>> {
    let word = if view.facts.system.installed.is_none() {
        s.starter_row_install
    } else if faraday_starter_home::build::update_offered(view) {
        s.starter_bar_update
    } else {
        return None;
    };
    Some(BarTool {
        icon: Icon::Download.into(),
        tip: Shown::plain(word),
        row: Shown::plain(word),
        press: lift(Press::InstallAction),
        lit: false,
        goes: 0,
    })
}

/// The frame of the Starter's own page: the rail on a window the rail's class, else the bar at
/// the foot; the top app bar with the page's name (Home's the wordmark) and, on a task page, its
/// way back; the install action and the ⋮ on a destination; the window's close on Linux.
#[must_use]
pub fn frame<'s, R: Pressed>(
    fill: Fill,
    view: &View<'s>,
    show: &Show<'s>,
    lift: impl Fn(Press) -> R + Copy,
) -> FrameModel<'s, R> {
    let s = show.strings();
    let Fill {
        shown,
        behind,
        menu,
        guide,
    } = fill;
    let mut frame = FrameModel::alone(Shown::plain(s.nav_badge_many));
    // The rail on a medium or expanded window, the bar on a compact one (§3.1d): no sidebar and
    // no Pi menu here.
    frame.destinations(
        faraday_present::compact_window(view),
        Shown::plain(s.nav_badge_many),
        destinations()
            .map(|page| Destination {
                icon: icon(page),
                label: Shown::plain(name(page, s)),
                press: lift(Press::Open(page)),
                current: page == shown,
            })
            .collect(),
    );
    let bar = &mut frame.top;
    bar.title = Shown::plain(name(shown, s));
    if is_destination(shown) {
        // The install action and the ⋮ belong to a destination's bar.
        bar.tools.extend(install_tool(view, s, lift));
        let rows = menu_rows(view, s, lift);
        if !rows.is_empty() {
            bar.more = Some(more(rows, menu, s, lift));
        }
    } else if let Some(to) = behind {
        bar.back = Some(faraday_present::way_back(
            Shown::plain(name(to, s)),
            lift(Press::Back),
            show,
        ));
    }
    if let Some(key) = guide {
        bar.tools.push(BarTool {
            icon: Icon::Help.into(),
            tip: Shown::plain(s.tip_guide),
            row: Shown::plain(s.bar_menu_guide),
            press: lift(Press::Help(Text::of(key))),
            lit: false,
            goes: 0,
        });
    }
    if close_offered(view) {
        bar.close = Some((Shown::plain(s.starter_tip_close), lift(Press::Close)));
    }
    // Home's bar is the wordmark with Starter beside it (F16), the bar's actions at its end.
    if shown == Page::Home {
        frame.head = Some(HeadModel {
            suffix: NameSuffix::Starter,
            pill: None,
            right: f32::MAX,
            receiver: None,
            bar: true,
        });
    }
    frame
}

/// The ⋮ and its menu, whose rows are `rows`: its Close is the frame's Back.
fn more<'s, R: Pressed>(
    rows: Vec<MenuLine<'s, R>>,
    open: bool,
    s: &'static Strings,
    lift: impl Fn(Press) -> R,
) -> More<'s, R> {
    More {
        press: lift(Press::Menu),
        tip: Shown::plain(s.tip_more),
        open,
        first: Vec::new(),
        last: rows,
        close: lift(Press::Back),
        close_label: Shown::plain(s.nav_close),
    }
}
