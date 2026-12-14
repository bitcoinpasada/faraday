use faraday_kernel::{Line, Refused, SelfTest, Show, View, Worded};
use faraday_organisms::menu::MenuLine;
use faraday_organisms::nav::{BackLink, WaysModel};
use faraday_organisms::nav::{
    Badge, Dest, More, NavModel, RailButton, RailModel, Raise, SidebarModel, TopBarModel,
};
use faraday_organisms::{ButtonModel, Icon, NameSuffix, Offered, Shown, Style};
use faraday_port::values::Anchor;
use faraday_present::{Present, ScreenModel, SearchPress, offer};
use faraday_templates::menu_page::FindModel;
use faraday_templates::screen::{
    FrameModel, Keyboard, Nav, Notice, SIDEBAR_W, Side, Stays, nav_of,
};

use crate::{App, AppPress, Body, DeviceApp, Msg, Over, Page, Press, Refusal};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Refusal::Device(r) => r.words(show),
        }
    }
}

impl Refused for Refusal {}

/// What `Root::frame` draws: the frame, the page the navigation shows and the sheets over it
/// (06 §4.4).
pub(crate) fn screen<'s>(
    app: &'s DeviceApp,
    settings: &'s faraday_settings::State,
    vaults: Option<&'s faraday_vaults::State>,
    view: &View<'s>,
    show: &Show<'s>,
) -> Option<ScreenModel<'s, Body<'s>, Over<'s>, Press>> {
    // A failed self-test draws its page alone (06 §7): whatever the navigation shows, no other
    // page, sheet or control is drawn, so none has a hit target.
    let failed = matches!(view.facts.selftest, SelfTest::Failed(_));
    let shown = if failed {
        Page::SelfTestFailed
    } else {
        app.frame().nav().shown()
    };
    let (mut body, page) = match shown {
        Page::Device(page) => {
            let body = faraday_device::body(app.device(), page, view, show);
            (Body::Device(Box::new(body)), faraday_device::anchor(page))
        }
        // The settings owner holds which of its two pages is shown (Settings or Set the time):
        // it is the one place that knows, so the page is drawn from it and the nav's
        // `Page::Settings(_)` only says that Settings is the destination.
        Page::Settings(_) => {
            let page = settings.page();
            (
                Body::Settings(<faraday_settings::Settings as Present>::present(
                    settings, view, show,
                )),
                faraday_settings::anchor(page),
            )
        }
        // The vault owner holds which of its pages is shown (the list, Unlock, a vault's
        // contents or the codes screen), as the settings owner does; the nav's `Page::Vaults(_)`
        // says that Vaults is the destination. A scope not built has no vault owner: nothing is
        // drawn.
        Page::Vaults(_) => {
            let model = <faraday_vaults::Vaults as Present>::present(vaults?, view, show);
            let anchor = faraday_vaults::anchor(&model);
            (Body::Vaults(model), anchor)
        }
        // The failed self-test page: the power feature's, as the online app draws it. A power
        // state that did not fail has nothing to draw.
        Page::SelfTestFailed => (
            Body::SelfTestFailed(faraday_power::Power::failed(
                app.device().power(),
                view,
                show,
            )?),
            faraday_power::ANCHORS[0],
        ),
    };
    if failed {
        return Some(ScreenModel {
            page,
            frame: FrameModel::alone(Shown::plain(show.strings().nav_badge_many)),
            body,
            over: Vec::new(),
            note: faraday_present::note_on(show),
            refused: faraday_present::refused_line(show),
            guide: None,
        });
    }
    let mut over: Vec<(Anchor, Over<'s>)> = faraday_device::over(app.device(), view, show)
        .into_iter()
        .map(|(anchor, sheet)| (anchor, Over::Device(sheet)))
        .collect();
    // A vault page's own sheets (the Load sheet, the sheet of seeds kept with no passphrase) sit
    // under the frame's (06 §4.4).
    if let (Page::Vaults(_), Some(vaults)) = (shown, vaults) {
        over.extend(
            faraday_vaults::sheets(vaults, view, show)
                .into_iter()
                .map(|(anchor, sheet)| (anchor, Over::Vaults(sheet))),
        );
    }
    over.extend(
        faraday_device::frame::sheets(app.device(), app.frame().sheets(), view, show)
            .into_iter()
            .map(|(anchor, sheet)| (anchor, Over::Frame(sheet))),
    );
    // The menu pages have the one search (Vaults' list too); Set the time, a vault's other pages
    // and the flows have none.
    let menu = match shown {
        Page::Device(page) => page.has_search(),
        Page::Settings(_) => settings.page() == faraday_settings::Page::Settings,
        Page::Vaults(_) => matches!(&body, Body::Vaults(m) if m.is_list()),
        _ => false,
    };
    let find = menu.then(|| {
        faraday_device::find_model(
            app.device(),
            show,
            faraday_settings::found_cards(app.device().find().as_str(), show.strings()),
        )
    });
    if let Some(find) = &find {
        body.fill_find(find);
    }
    // Settings' and the vaults' pages below their top page give their own way back: the owner
    // knows which of its pages is shown, and the nav does not.
    let owned = match shown {
        Page::Settings(_) => {
            faraday_settings::way_back(settings, show).map(|b| b.map(Press::Settings))
        }
        Page::Vaults(_) => vaults
            .and_then(|vaults| faraday_vaults::way_back(vaults, view, show))
            .map(|b| b.map(Press::Vaults)),
        _ => None,
    };
    // Settings' open card names the bar on a compact window, where it stands alone.
    let owner_title = match shown {
        Page::Settings(_) => {
            faraday_settings::bar_title(settings, show, faraday_present::compact_window(view))
        }
        _ => None,
    };
    Some(ScreenModel {
        page,
        frame: frame_model(
            app,
            find.as_ref(),
            (owned, owner_title),
            !over.is_empty(),
            vaults.map_or(0, faraday_vaults::flows_in_progress),
            view,
            show,
        ),
        body,
        over,
        note: faraday_present::note_on(show),
        refused: faraday_present::refused_line(show),
        // Guide beside the page, as the pane or the strip: the screen template places it.
        guide: faraday_device::frame::guide_beside(app.device(), view, show)
            .map(|g| (g.kind(), g.drawn(guide_press))),
    })
}

/// The template's kind of notice for the composite's.
fn stays_of(stays: faraday_device::Stays) -> Stays<Press> {
    let lift = |p| Press::App(AppPress::Device(p));
    match stays {
        faraday_device::Stays::Closed(p) => Stays::Closed(lift(p)),
        faraday_device::Stays::Escaped(p) => Stays::Escaped(lift(p)),
        faraday_device::Stays::Warns => Stays::Warns,
    }
}

/// The page a destination opens.
fn dest_page(dest: Dest_) -> Page {
    use faraday_device::Page as D;
    match dest {
        Dest_::Home => Page::Device(D::Home),
        Dest_::Check => Page::Device(D::CHECK),
        Dest_::Wallets => Page::Device(D::WALLETS),
        Dest_::Files => Page::Device(D::FILES),
        Dest_::Vaults => Page::Vaults(faraday_vaults::Page::Vaults),
        Dest_::Tools => Page::Device(D::TOOLS),
        Dest_::Settings => Page::Settings(faraday_settings::Page::Settings),
    }
}

/// What a press of the device composite's is in the app's.
fn guide_press(press: faraday_device::Press) -> Press {
    Press::App(AppPress::Device(press))
}

/// A destination's name, as the bar and the way back say it; none for no destination.
fn dest_name(dest: Option<Dest_>, s: &'static faraday_strings::Strings) -> &'static str {
    match dest {
        Some(Dest_::Home) => s.compact_home,
        Some(Dest_::Check) => s.compact_check,
        Some(Dest_::Wallets) => s.compact_wallets,
        Some(Dest_::Files) => s.compact_files,
        Some(Dest_::Vaults) => s.compact_vaults,
        Some(Dest_::Tools) => s.compact_tools,
        Some(Dest_::Settings) => s.compact_settings,
        None => "",
    }
}

/// The destinations of the device app (06 §4.3), in the bar's order.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Dest_ {
    Home,
    Check,
    Wallets,
    Files,
    Vaults,
    Tools,
    Settings,
}

impl Dest_ {
    /// The destination's place in the badges the device composite fills, if it has one.
    fn tab(self) -> Option<faraday_device::Tab> {
        use faraday_device::Tab;
        match self {
            Dest_::Wallets => Some(Tab::Wallets),
            Dest_::Files => Some(Tab::Files),
            Dest_::Vaults => Some(Tab::Vaults),
            Dest_::Tools => Some(Tab::Tools),
            Dest_::Home | Dest_::Check | Dest_::Settings => None,
        }
    }
}

/// The destination a page belongs under, if it is under one.
fn under(page: Page) -> Option<Dest_> {
    use faraday_device::Page as D;
    match page {
        Page::Device(D::Home) => Some(Dest_::Home),
        Page::Device(D::Checks(_)) => Some(Dest_::Check),
        Page::Device(D::Wallets(_)) => Some(Dest_::Wallets),
        Page::Device(D::Files(_)) => Some(Dest_::Files),
        Page::Device(D::Tools(_)) => Some(Dest_::Tools),
        Page::Vaults(_) => Some(Dest_::Vaults),
        Page::Settings(_) => Some(Dest_::Settings),
        Page::Device(D::Keys(_) | D::Signing(_)) | Page::SelfTestFailed => None,
    }
}

/// The destination lit while `nav`'s page is shown. A page lights its own destination; a tool
/// opened from Tools or Check lights the one it was opened from, whichever area holds it; a flow
/// with no destination of its own (New key, Spend, Sign a message) lights the one of the page it
/// was begun from, and of that page's own begun-from where it has none either.
fn lit(nav: &faraday_kernel::Nav<Page>) -> Option<Dest_> {
    use faraday_device::Page as D;
    let shown = nav.shown();
    let tool = matches!(shown, Page::Device(p) if !p.has_search() && !matches!(p, D::Files(_)));
    if tool && let Some(from @ (Dest_::Tools | Dest_::Check)) = nav.begun_of(shown).and_then(under)
    {
        return Some(from);
    }
    let mut page = shown;
    for _ in 0..4 {
        if let Some(dest) = under(page) {
            return Some(dest);
        }
        page = nav.begun_of(page)?;
    }
    None
}

/// Home's first actions beside the bar's search (`main`'s Home top row): the three tonal buttons
/// and the one Start button that stands for them where they do not fit.
fn ways<'s>(
    app: &'s DeviceApp,
    view: &View<'s>,
    s: &'static faraday_strings::Strings,
) -> WaysModel<'s, Press> {
    use faraday_home::Press as H;
    let press = |p: H| Press::App(AppPress::Device(faraday_device::Press::Home(p)));
    let offered = |p: H| {
        offer::<Press, App>(
            app,
            &Msg::from(AppPress::Device(faraday_device::Press::Home(p.clone()))),
            press(p),
            view,
        )
    };
    // The bar's pills are text only (F323).
    let button = |label: &'static str, p: H| ButtonModel {
        label: Shown::plain(label),
        style: Style::Tonal,
        offered: offered(p),
        chosen: false,
        icon: None,
    };
    WaysModel {
        pills: [
            Some(button(s.home_ways_new_short, H::Make)),
            Some(button(s.home_ways_restore_short, H::Restore)),
            // A way whose page is not wired is not drawn (`faraday_kernel::wired`).
            faraday_kernel::wired::SPEND_BACKUP
                .then(|| button(s.home_ways_spend_short, H::SpendBackup)),
        ]
        .into_iter()
        .flatten()
        .collect(),
        start: ButtonModel {
            label: Shown::plain(s.home_ways_start),
            style: Style::Filled,
            offered: offered(H::Make),
            chosen: false,
            icon: None,
        },
        pills_ok: true,
        raise: Some(Raise::Level),
    }
}

/// The top app bar's ⋮ and its rows (06 §4.5, S18). The bar's tools, Cancel and Add randomness
/// are of features not built yet, so the rows are Settings on the navigation bar's windows and,
/// on the small panel off Home, Lock (while something is held) and Power off.
fn more<'s>(
    app: &'s DeviceApp,
    view: &View<'s>,
    s: &'static faraday_strings::Strings,
    small: bool,
) -> Option<More<'s, Press>> {
    let row = |label: &'static str, p: AppPress| {
        MenuLine::Item(
            Shown::plain(label),
            offer::<Press, App>(app, &Msg::from(p.clone()), Press::App(p), view),
            false,
        )
    };
    let display = &view.facts.display;
    let mut last = Vec::new();
    if faraday_templates::screen::bar_window(
        display.width,
        display.height,
        display.dpi,
        faraday_present::window_by(view),
    ) {
        last.push(row(
            s.compact_settings,
            AppPress::Open(dest_page(Dest_::Settings)),
        ));
    }
    if small && app.frame().nav().shown() != Page::Device(faraday_device::Page::Home) {
        let holds = view.facts.holds;
        if holds.kept || holds.typed || holds.session {
            last.push(row(s.compact_lock, AppPress::Lock));
        }
        last.push(row(s.nav_power_off, AppPress::Power));
    }
    if last.is_empty() {
        return None;
    }
    Some(More {
        press: Press::App(AppPress::More),
        tip: Shown::plain(s.nav_more),
        open: app
            .frame()
            .sheets()
            .contains(&faraday_kernel::FrameSheet::Menu),
        first: Vec::new(),
        last,
        close: Press::App(AppPress::Back),
        close_label: Shown::plain(s.nav_close),
    })
}

/// The navigation, the top app bar and, on the wide layout, the bar's search (06 §4.4). Home's
/// model holds the page's search row only, so the bar's is built here from the same state.
/// The on-screen keyboard's Shift and symbol layer, as presses of the app.
fn osk_keys(app: &DeviceApp) -> faraday_organisms::keyboard::Keys {
    let (shift, symbols) = app.osk_layers();
    faraday_organisms::keyboard::Keys {
        shift,
        symbols,
        ..Default::default()
    }
}

/// The press of a keyboard key that is not typing: Shift and the symbol layer each their own.
/// The keyboard sends this only for those two (Show and Hide press nothing on a field's
/// keyboard, and the typing keys are the field's route), so any other is Shift's.
fn osk_press(press: faraday_organisms::keyboard::OskPress) -> Press {
    use faraday_organisms::keyboard::OskPress;
    Press::App(match press {
        OskPress::Symbols => AppPress::Symbols,
        _ => AppPress::Shift,
    })
}

/// The press of the sidebar's and the rail's Scan, while the adapter lists a camera.
fn scan_press(view: &View<'_>) -> Option<Press> {
    faraday_device::frame::scan_open(view).map(|p| Press::App(AppPress::Device(p)))
}

pub(crate) fn frame_model<'s>(
    app: &'s DeviceApp,
    find: Option<&FindModel<'s, SearchPress>>,
    owner: (Option<BackLink<'s, Press>>, Option<Shown<'s>>),
    sheet_up: bool,
    vault_flows: usize,
    view: &View<'s>,
    show: &Show<'s>,
) -> FrameModel<'s, Press> {
    let (owned, owner_title) = owner;
    let s = show.strings();
    let shown = app.frame().nav().shown();
    let here = under(shown);
    // The tab lit: a flow keeps the tab it was opened from lit, as Material's navigation does for
    // a destination's pages (WORKSPACE §16).
    let lit = lit(app.frame().nav());
    // A step that must not be left (a key being made) has no ⋮ and leads nowhere.
    let stays = matches!(shown, Page::Device(page) if app.device().must_stay(page));
    // The navigation the window gets (04 V10): the Pi's menu, the bar, the rail or the sidebar.
    let d = &view.facts.display;
    let nav = nav_of(d.width, d.height, d.dpi, faraday_present::window_by(view));
    // The small panel (compact and short, 04 V10) is the one the Pi's menu serves.
    let small = nav == Nav::Menu;
    // What waits on each destination, filled by the device composite for both products. The
    // flows in progress are the expanded rail's second badge alone.
    let badges = app.device().badges(view, vault_flows);
    let wide = nav == Nav::Sidebar;
    // Every destination, in the rail's order (main's `rail`): Settings last, under a divider.
    let dest_of = |(dest, icon, label): (Dest_, Icon, &'static str)| {
        let press = Press::App(AppPress::Open(dest_page(dest)));
        let (badge, flows) = dest.tab().map_or((Badge::None, 0), |tab| badges.of(tab));
        Dest {
            icon: icon.into(),
            label: Shown::plain(label),
            offered: offer::<Press, App>(
                app,
                &Msg::from(AppPress::Open(dest_page(dest))),
                press,
                view,
            ),
            current: lit == Some(dest),
            badge,
            flows: if wide { flows } else { 0 },
            // The bar keeps five destinations; Check and Settings are the rail's (`main`).
            bar: !matches!(dest, Dest_::Check | Dest_::Settings),
        }
    };
    // Guide in the rail and the sidebar, under the divider, opens as the bar's ? does.
    let spot = crate::guide_key::guide_spot(app, shown, view);
    let guide_dest = || {
        let open = faraday_device::frame::guide_open(view, spot.0, spot.1);
        let msg = Msg::from(AppPress::Device(open.clone()));
        let press = guide_press(open);
        Dest {
            icon: Icon::Help.into(),
            label: Shown::plain(s.compact_guide),
            offered: offer::<Press, App>(app, &msg, press, view),
            current: false,
            badge: Badge::None,
            flows: 0,
            bar: false,
        }
    };
    let all = [
        (Dest_::Home, Icon::House, s.compact_home),
        (Dest_::Check, Icon::Verify, s.compact_check),
        (Dest_::Wallets, Icon::Wallet, s.compact_wallets),
        (Dest_::Files, Icon::File, s.compact_files),
        (Dest_::Vaults, Icon::Vault, s.compact_vaults),
        (Dest_::Tools, Icon::Tools, s.compact_tools),
        (Dest_::Settings, Icon::Settings, s.compact_settings),
    ];
    let many = || Shown::plain(s.nav_badge_many);
    // The rail and the sidebar carry the destinations, so the foot's bar has none; the Pi's
    // Home is the menu of places, so no bar there either.
    let (dests, side) = match nav {
        Nav::Rail => {
            let (top, under) = all.split_at(all.len() - 1);
            let rail = RailModel {
                nav: NavModel {
                    dests: top.iter().copied().map(dest_of).collect(),
                    many: many(),
                },
                under: std::iter::once(guide_dest())
                    .chain(under.iter().copied().map(dest_of))
                    .collect(),
                foot: Vec::new(),
                // Scan, while a camera is listed; with none, no button.
                button: scan_press(view).map(|press| RailButton {
                    icon: Icon::Scan,
                    label: Shown::plain(s.home_scan),
                    press,
                }),
                mark: true,
            };
            (Vec::new(), Side::Rail(rail))
        }
        Nav::Sidebar => {
            let sidebar = SidebarModel {
                w: SIDEBAR_W,
                suffix: NameSuffix::Offline,
                tabs: all
                    .iter()
                    .copied()
                    .map(dest_of)
                    .chain(std::iter::once(guide_dest()))
                    .collect(),
                many: many(),
                // Scan, enabled while a camera is listed, dimmed with none.
                scan: ButtonModel {
                    label: Shown::plain(s.home_scan),
                    style: Style::Tonal,
                    offered: scan_press(view).map_or(Offered::No, Offered::Yes),
                    chosen: false,
                    icon: Some(Icon::Scan),
                },
                lock_held: None,
            };
            (Vec::new(), Side::Sidebar(sidebar))
        }
        Nav::Menu if shown == Page::Device(faraday_device::Page::Home) => (Vec::new(), Side::None),
        Nav::Menu | Nav::Bar => (all.iter().copied().map(dest_of).collect(), Side::None),
    };
    let title = owner_title.unwrap_or_else(|| Shown::plain(dest_name(here, s)));
    // The way back (DESIGN §4.1, F77): the owner's where it gives one; else, on a page below its
    // destination's top page (on the Pi's menu, every page but Home), Back to the page behind,
    // named after its destination, as its bar named it.
    let top = here.is_some_and(|dest| dest_page(dest) == shown);
    let home = shown == Page::Device(faraday_device::Page::Home);
    let named = |to: Page| {
        let press = Press::App(AppPress::Back);
        match dest_name(under(to), s) {
            // A key's or a signing page has no destination to name: Back alone.
            "" => BackLink {
                name: Shown::plain(s.tip_back),
                phrase: Shown::plain(s.tip_back),
                tip: Shown::plain(s.tip_back),
                press,
            },
            name => faraday_present::way_back(Shown::plain(name), press, show),
        }
    };
    let back = owned.or_else(|| {
        if home || (top && !small) {
            return None;
        }
        Some(named(app.frame().nav().behind()?))
    });
    // A flow opened again from another page leaves to the page it was first begun from: its
    // first step's Back is named after that page, not the page behind (06 §4.3).
    let nav = app.frame().nav();
    let leave = nav
        .leave_to()
        .filter(|to| Some(*to) != nav.behind())
        .map(named);
    // The one search is in the bar of every menu page, Home's first actions beside it.
    let search = find.map(|find| {
        find.bar_search(
            |p| Press::App(AppPress::Device(faraday_device::Press::Find(p))),
            Some(ways(app, view, s)),
        )
    });
    // A job no step flow starts says so along the window's foot (04 §12.6.3).
    #[allow(
        clippy::disallowed_methods,
        reason = "V27: the product frame's busy line"
    )]
    let busy = faraday_present::foot(view.running, show);
    FrameModel {
        nav: NavModel {
            dests,
            many: many(),
        },
        top: TopBarModel {
            back,
            title,
            pill_w: 0.0,
            item_name: false,
            in_sheet: false,
            under: None,
            right: f32::MAX,
            // The small panel's bar has no power button: Lock and Power off are the ⋮'s rows.
            power: (!small).then(|| (Press::App(AppPress::Power), Shown::plain(s.tip_power))),
            tools: faraday_device::frame::guide_tool(view, show, spot.0, spot.1, guide_press)
                .into_iter()
                .collect(),
            more: if stays {
                None
            } else {
                more(app, view, s, small)
            },
            cancel: None,
            choices: None,
            leave,
        },
        busy,
        search,
        side,
        keyboard: Some(Keyboard {
            up: app.keyboard_up(),
            button: Some((Press::App(AppPress::Keyboard), Shown::plain(s.tip_keyboard))),
            ..Keyboard::for_fields(Shown::plain(s.app_done), osk_keys(app), osk_press)
        }),
        pills: None,
        tip: None,
        // What was plugged in at start, the keyboards held back, a stick in the way.
        notices: faraday_device::notices(app.device(), device_page(shown), view, show, sheet_up)
            .into_iter()
            .map(|(text, stays)| Notice {
                text: Shown::made(text),
                stays: stays_of(stays),
            })
            .collect(),
        keyboard_button: None,
        // The Pi's Home's head stands in the top app bar's place; its mode pill opens Settings at
        // the Mode card until the mode sheet takes it over.
        head: (small && home).then(|| {
            faraday_present::help::head(
                view,
                show,
                NameSuffix::Offline,
                Press::App(AppPress::Device(faraday_device::Press::Find(
                    SearchPress::Setting(faraday_present::help::MODE_CARD),
                ))),
            )
        }),
        held: None,
    }
}

/// The device page `page` is, if it is one: the frame's stick notice reads its declaration.
fn device_page(page: Page) -> Option<faraday_device::Page> {
    match page {
        Page::Device(p) => Some(p),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use faraday_app_test::TestView;
    use faraday_kernel::{Carried, Feature};

    use super::*;

    /// Invariant: With the navigation on Settings the screen draws the settings owner's page, not a page of the device composite or an unbuilt one.
    /// Regression: The frame names Settings while the body is a todo, or the body is Home's.
    /// Owner: app
    #[test]
    fn the_screen_on_settings_draws_the_settings_page() {
        let view = TestView::device();
        let cx = view.ctx();
        let (mut app, _) = <App as Feature>::start(&mut Carried::empty(), &cx);
        let (settings, _) =
            <faraday_settings::Settings as Feature>::start(&mut Carried::empty(), &cx);
        let _ = app
            .parts()
            .1
            .nav_mut()
            .open(Page::Settings(faraday_settings::Page::Settings));
        view.showing(|view, show| {
            let model = screen(&app, &settings, None, view, show);
            assert!(matches!(model.map(|m| m.body), Some(Body::Settings(_))));
        });
    }

    /// What reaches Settings on a display of `width` x `height` at `dpi`: the rail or sidebar
    /// destination, the bar's, or Home's own place (the Pi's menu), and whether a rail is drawn.
    fn settings_from(width: u16, height: u16, dpi: u16) -> (&'static str, bool) {
        let view = TestView::device().with_display(width, height).with_dpi(dpi);
        let cx = view.ctx();
        let (app, _) = <App as Feature>::start(&mut Carried::empty(), &cx);
        view.showing(|view, show| {
            let model = frame_model(&app, None, (None, None), false, 0, view, show);
            let opens = |d: &Dest<'_, Press>| {
                matches!(
                    d.offered,
                    Offered::Yes(Press::App(AppPress::Open(Page::Settings(_))))
                )
            };
            match &model.side {
                Side::Rail(r) => ("rail", r.under.iter().chain(&r.nav.dests).any(opens)),
                Side::Sidebar(s) => ("sidebar", s.tabs.iter().any(opens)),
                Side::None if model.nav.dests.iter().any(opens) => ("bar", true),
                // The Pi's Home lists Settings as a place of its own.
                Side::None => (
                    "menu",
                    faraday_home::small_panel(
                        &view.facts.display,
                        faraday_present::window_by(view),
                    ),
                ),
            }
        })
    }

    /// Invariant: Settings is reached on every window size: from the rail, the sidebar, the bar or Home's menu, and the rail is not drawn on a phone-size window.
    /// Regression: The frame presents no rail or sidebar, so no control reaches Settings on a window 600 dp wide or wider or on a short compact one.
    /// Owner: app
    #[test]
    fn settings_is_reached_on_every_window() {
        assert_eq!(settings_from(1024, 600, 170), ("rail", true));
        assert_eq!(settings_from(1280, 800, 160), ("sidebar", true));
        assert_eq!(settings_from(500, 400, 96), ("rail", true));
        assert_eq!(settings_from(400, 500, 160), ("rail", true));
        assert_eq!(settings_from(500, 400, 160), ("menu", true));
        assert_eq!(settings_from(480, 640, 286), ("menu", true));
        // A phone-size window has the bar and no rail; its Settings is the ⋮ menu's.
        assert_eq!(settings_from(1080, 2400, 420).0, "bar");
    }
}
