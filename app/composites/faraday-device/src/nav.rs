//! The navigation and the top app bar, filled once (04 §12.6, K22): both products declare their
//! pages and how a press of the frame reaches their app, and this builds the frame's model. No
//! product builds a destination, the rail, the sidebar, the bar's tools, its power button's menu,
//! the mode pill or the mode sheet itself, so a new product cannot fill them wrong.

use faraday_kernel::{Nav as Pages, Public, Show, View};
use faraday_organisms::menu::MenuLine;
use faraday_organisms::nav::{
    BackLink, Badge, BarTool, Dest, ModePill, More, NavModel, RailButton, RailModel, Raise,
    SidebarModel, TopBarModel, WaysModel,
};
use faraday_organisms::{ButtonModel, FabModel, Icon, NameSuffix, Offered, Pressed, Shown, Style};
use faraday_present::SearchPress;
use faraday_templates::menu_page::FindModel;
use faraday_templates::screen::{
    FrameModel, Keyboard, Nav, Notice, PillsModel, PillsPlace, SIDEBAR_W, Side, Stays, StickState,
    nav_of,
};
use faraday_text::Text;

use crate::{Page as DevicePage, Press as DevicePress, State};

/// The destinations of the app (06 §4.3), in the rail's order. Transfer is not one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Home.
    Home,
    /// Check.
    Check,
    /// Wallets.
    Wallets,
    /// Files.
    Files,
    /// Vaults.
    Vaults,
    /// Tools.
    Tools,
    /// Settings.
    Settings,
}

impl Place {
    /// Every destination, in the rail's order: Settings last, under a divider.
    const ALL: [(Place, Icon); 7] = [
        (Place::Home, Icon::House),
        (Place::Check, Icon::Verify),
        (Place::Wallets, Icon::Wallet),
        (Place::Files, Icon::File),
        (Place::Vaults, Icon::Vault),
        (Place::Tools, Icon::Tools),
        (Place::Settings, Icon::Settings),
    ];

    /// The destination's place in the badges, if it has one.
    fn tab(self) -> Option<crate::Tab> {
        use crate::Tab;
        match self {
            Place::Wallets => Some(Tab::Wallets),
            Place::Files => Some(Tab::Files),
            Place::Vaults => Some(Tab::Vaults),
            Place::Tools => Some(Tab::Tools),
            Place::Home | Place::Check | Place::Settings => None,
        }
    }

    /// The destination's name, as the bar and the way back say it.
    fn name(self, s: &'static faraday_strings::Strings) -> &'static str {
        match self {
            Place::Home => s.compact_home,
            Place::Check => s.compact_check,
            Place::Wallets => s.compact_wallets,
            Place::Files => s.compact_files,
            Place::Vaults => s.compact_vaults,
            Place::Tools => s.compact_tools,
            Place::Settings => s.compact_settings,
        }
    }
}

/// What a product's pages are to the navigation: the page a destination opens, the destination a
/// page belongs under and the device composite's page it is, if it is one.
pub trait Places: Copy + Eq + Public {
    /// The page a destination opens.
    fn of(place: Place) -> Self;
    /// The destination a page belongs under, if it is under one.
    fn under(self) -> Option<Place>;
    /// The device composite's page this is, if it is one.
    fn device(self) -> Option<DevicePage>;
}

/// A press of the frame, as the product maps it to its own.
#[derive(Clone, PartialEq)]
pub enum FramePress {
    /// Opens a destination.
    Open(Place),
    /// A press of the device composite's.
    Device(DevicePress),
    /// Back.
    Back,
    /// The ⋮: its menu comes up.
    More,
    /// The power button: its menu comes up.
    PowerMenu,
    /// The mode pill: the mode sheet comes up.
    ModeMenu,
    /// Home's Start button: its menu comes up under it.
    StartMenu,
    /// Lock, which asks first.
    Lock,
    /// Restart: the Power sheet.
    Restart,
    /// Power off: the Power sheet.
    PowerOff,
    /// A mode asked for, by `Mode::index`: the settings owner's `ModeAsk`.
    Mode(u8),
}

/// How the product reaches its app from the frame: each press of the frame as the product's own,
/// and as the control is offered by the app's gate (A10, V11).
pub struct Declares<'a, R, L> {
    /// The product's press for a press of the frame.
    pub press: &'a dyn Fn(FramePress) -> R,
    /// The same press as the app offers it: its gate's refusal, or yes.
    pub offered: &'a dyn Fn(FramePress) -> Offered<R>,
    /// The device composite's press as the product's, for what a model keeps (a search's press,
    /// a notice's ×): a function of nothing, since a search's lift outlives the frame.
    pub lift: L,
}

/// What the frame is filled from.
pub struct Fill<'a, 's, R, P: Places, L> {
    /// The device composite.
    pub device: &'s State,
    /// The pages shown and kept.
    pub nav: &'s Pages<P>,
    /// The sheets standing, the top one first.
    pub sheets: &'s [faraday_kernel::FrameSheet],
    /// The page shown.
    pub shown: P,
    /// How the product reaches its app.
    pub declares: Declares<'a, R, L>,
    /// The word after the wordmark: OFFLINE on the device, DEMO in the desktop app.
    pub suffix: NameSuffix,
    /// The page's guide: its key, and whether the supporting pane's place is free for it.
    pub spot: (&'static str, bool),
    /// The one search, where the page has it.
    pub find: Option<&'a FindModel<'s, SearchPress>>,
    /// A page below the owner's top page gives its own way back and, on a compact window, its own
    /// title: the owner knows which of its pages is shown, and the navigation does not.
    pub owner: (Option<BackLink<'s, R>>, Option<Shown<'s>>),
    /// A sheet stands over the page.
    pub sheet_up: bool,
    /// The flows in progress under Vaults.
    pub vault_flows: usize,
    /// What a key typed on an owner's page shown may be, as the owner declares it; none on a page
    /// of the device composite, which declares its own (`Page::typing`).
    pub owner_typing: Option<faraday_organisms::Typing>,
    /// Vaults opened Make a new vault in place of its empty list: the page's Back is to the page
    /// Vaults was pressed on, on every layout.
    pub owner_alone: bool,
    /// The step of the owner's page shown has a press that draws the system's randomness, as the
    /// owner declares it; a page of the device composite says its own (`State::draws_at_press`).
    pub owner_draws: bool,
}

/// The frame of a page: the navigation, the top app bar, the search, the notices that stay, the
/// busy line, the mode sheet. The product adds what is its own (the on-screen keyboard, the strip
/// of stick pills, a held app's way back).
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the frame's parts are filled in one place (04 §12.6)"
)]
pub fn frame<'s, R, P, L>(
    fill: Fill<'_, 's, R, P, L>,
    view: &View<'s>,
    show: &Show<'s>,
) -> FrameModel<'s, R>
where
    R: Pressed,
    P: Places,
    L: Fn(DevicePress) -> R + Copy + Send + Sync + 'static,
{
    let Fill {
        device,
        nav: pages,
        sheets,
        shown,
        declares: d,
        suffix,
        spot,
        find,
        owner: (owned, owner_title),
        sheet_up,
        vault_flows,
        owner_typing,
        owner_alone,
        owner_draws,
    } = fill;
    // A page that may take a secret asks for the stick out with nothing held too.
    let private = shown
        .device()
        .map(|page| page.typing())
        .or(owner_typing)
        .is_some_and(|typing| typing.is_private());
    let s = show.strings();
    let here = shown.under();
    let lit = lit(pages);
    // A step that must not be left (a key being made) has no ⋮ and leads nowhere.
    let stays = shown.device().is_some_and(|page| device.must_stay(page));
    // The navigation the window gets (04 V10): the Pi's menu, the bar, the rail or the sidebar.
    let display = &view.facts.display;
    let window = nav_of(
        display.width,
        display.height,
        display.dpi,
        faraday_present::window_by(view),
    );
    // The small panel (compact and short, 04 V10) is the one the Pi's menu serves.
    let small = window == Nav::Menu;
    let wide = window == Nav::Sidebar;
    let home = shown == P::of(Place::Home);
    // What waits on each destination. The flows in progress are the expanded rail's second badge
    // alone.
    let badges = device.badges(view, vault_flows);
    let many = || Shown::plain(s.nav_badge_many);
    let dest_of = |(place, icon): (Place, Icon)| {
        let (badge, flows) = place.tab().map_or((Badge::None, 0), |tab| badges.of(tab));
        Dest {
            icon: icon.into(),
            label: Shown::plain(place.name(s)),
            offered: (d.offered)(FramePress::Open(place)),
            current: lit == Some(place),
            badge,
            flows: if wide { flows } else { 0 },
            // The bar keeps five destinations; Check and Settings are the rail's (`main`).
            bar: !matches!(place, Place::Check | Place::Settings),
        }
    };
    // Guide in the rail and the sidebar, under the divider, opens as the bar's ? does.
    let guide_dest = || {
        let open = crate::frame::guide_open(view, spot.0, spot.1);
        Dest {
            icon: Icon::Help.into(),
            label: Shown::plain(s.compact_guide),
            offered: (d.offered)(FramePress::Device(open)),
            current: false,
            badge: Badge::None,
            flows: 0,
            bar: false,
        }
    };
    // Scan, while the adapter lists a camera.
    let scan = crate::frame::scan_open(view);
    let (dests, side) = match window {
        Nav::Rail => {
            let (top, under) = Place::ALL.split_at(Place::ALL.len() - 1);
            let rail = RailModel {
                nav: NavModel {
                    dests: top.iter().copied().map(dest_of).collect(),
                    many: many(),
                },
                under: std::iter::once(guide_dest())
                    .chain(under.iter().copied().map(dest_of))
                    .collect(),
                // Lock and Power off are the top app bar's power button's menu (F304).
                foot: Vec::new(),
                // With no camera listed, no button.
                button: scan.clone().map(|p| RailButton {
                    icon: Icon::Scan,
                    label: Shown::plain(s.home_scan),
                    press: (d.press)(FramePress::Device(p)),
                }),
                mark: true,
            };
            (Vec::new(), Side::Rail(rail))
        }
        Nav::Sidebar => {
            let sidebar = SidebarModel {
                w: SIDEBAR_W,
                suffix,
                tabs: Place::ALL
                    .iter()
                    .copied()
                    .map(dest_of)
                    .chain(std::iter::once(guide_dest()))
                    .collect(),
                many: many(),
                // Scan, enabled while a camera is listed, dimmed with none.
                scan: ButtonModel::new(
                    Shown::plain(s.home_scan),
                    Style::Tonal,
                    scan.clone()
                        .map_or(Offered::No, |p| (d.offered)(FramePress::Device(p))),
                )
                .icon(Icon::Scan),
                // What holds the idle lock, a tag at the foot (a key kept nowhere while it is made).
                lock_held: view
                    .facts
                    .holds
                    .holds_idle_off
                    .then(|| Shown::plain(s.lock_held_pill)),
            };
            (Vec::new(), Side::Sidebar(sidebar))
        }
        Nav::Menu if home => (Vec::new(), Side::None),
        Nav::Menu | Nav::Bar => (
            Place::ALL.iter().copied().map(dest_of).collect(),
            Side::None,
        ),
    };
    let title = owner_title.unwrap_or_else(|| Shown::plain(here.map_or("", |p| p.name(s))));
    // The way back (DESIGN §4.1, F77): the owner's where it gives one; else, on a page below its
    // destination's top page (on the Pi's menu, every page but Home), Back to the page behind,
    // named after its destination, as its bar named it.
    let top = here.is_some_and(|p| P::of(p) == shown);
    // Back that says what it does, not where it lands.
    let alone = |name: &'static str| BackLink {
        name: Shown::plain(name),
        phrase: Shown::plain(name),
        tip: Shown::plain(name),
        press: (d.press)(FramePress::Back),
    };
    let named = |to: P| match to.under().map_or("", |p| p.name(s)) {
        // A key's or a signing page has no destination to name: Back alone.
        "" => alone(s.tip_back),
        name => faraday_present::way_back(Shown::plain(name), (d.press)(FramePress::Back), show),
    };
    // A page that gives its own way back (a vault's GPG keys, a key's details) is below its
    // destination's list, which alone floats Scan.
    let below = owned.is_some();
    let back = owned.or_else(|| {
        if home || (top && !small && !owner_alone) {
            return None;
        }
        // Over the correction of a codex32 string Back stays on the page, the string as typed.
        if shown.device().is_some_and(|page| page.is_add_key())
            && device.keys().add_key().correcting()
        {
            return Some(alone(s.codex32_correct_check_boxes));
        }
        Some(named(pages.behind()?))
    });
    // A flow opened again from another page leaves to the page it was first begun from: its
    // first step's Back is named after that page, not the page behind (06 §4.3).
    let leave = pages
        .leave_to()
        .filter(|to| Some(*to) != pages.behind())
        .map(named);
    // The one search is in the bar of every menu page, Home's first actions beside it.
    let search = find.map(|find| {
        let lift = d.lift;
        find.bar_search(
            move |p| lift(DevicePress::Find(p)),
            Some(ways(&d, shown.device(), s)),
        )
    });
    // A job no step flow starts says so along the window's foot (04 §12.6.3).
    #[allow(
        clippy::disallowed_methods,
        reason = "V27: the product frame's busy line"
    )]
    let busy = faraday_present::foot(view.running, show);
    let menu = |sheet| sheets.contains(&sheet);
    let mut tools = bar_tools(&d, device, view, show, spot);
    let mut more = (!stays)
        .then(|| more(&d, view, s, small, menu(faraday_kernel::FrameSheet::Menu)))
        .flatten();
    // On the Pi's panel a step whose press draws the system's randomness has Add randomness in
    // the ⋮, drawn there even where the tools fit, and the ? goes in with it
    // (`docs/OWN-RANDOMNESS.md` §8.3).
    let draws = small
        && (owner_draws
            || shown
                .device()
                .is_some_and(|page| device.draws_at_press(page)));
    if let Some(more) = more.as_mut().filter(|_| draws) {
        let own = FramePress::Device(DevicePress::AddRandomness);
        more.first = vec![MenuLine::Item(
            Shown::plain(s.own_add_randomness),
            (d.offered)(own),
            false,
        )];
        // The ? is the first tool (`bar_tools`).
        if let Some(guide) = tools.first_mut() {
            guide.folds = true;
        }
    }
    FrameModel {
        nav: NavModel {
            dests,
            many: many(),
        },
        top: TopBarModel {
            back,
            title,
            pill: mode_pill(&d, view, s, wide),
            item_name: false,
            in_sheet: false,
            under: None,
            right: f32::MAX,
            // The small panel's bar has no power button: Lock and Power off are the ⋮'s rows.
            power: (!small)
                .then(|| power_menu(&d, view, s, menu(faraday_kernel::FrameSheet::PowerMenu))),
            tools,
            more,
            cancel: None,
            choices: None,
            leave,
            close: None,
        },
        busy,
        search,
        side,
        keyboard: None::<Keyboard<'s, R>>,
        pills: stick_pills(device, shown.device(), view, s),
        tip: None,
        // Whether the page stood the session pane, for the sidebar's Scan to stand in its place
        // (`docs/SESSION-PANE.md`).
        room: Some((
            faraday_scan::PANE_ROOM,
            (d.lift)(DevicePress::Scan(faraday_scan::Press::Room(true))),
            (d.lift)(DevicePress::Scan(faraday_scan::Press::Room(false))),
        )),
        // The idle warning only warns: the pane's scan stands under it, a read card kept
        // (`docs/SESSION-PANE.md`).
        warning: Some(faraday_power::Which::IdleWarn.anchor()),
        // Scan floats over the foot of a top page on the phone-size window, where no rail holds
        // it, as Home's does; the Pi's menu floats it on Home alone (`docs/LAYOUT.md` §15, as
        // `main`'s `scan_floats`): the menu page template stands it.
        floating: scan
            .filter(|_| window == Nav::Bar && top && !home && !below)
            .filter(|_| {
                matches!(
                    here,
                    Some(
                        Place::Check | Place::Wallets | Place::Files | Place::Vaults | Place::Tools
                    )
                )
            })
            .map(|p| FabModel {
                icon: Icon::Scan,
                label: Shown::plain(s.compact_scan),
                offered: Offered::Yes((d.press)(FramePress::Device(p))),
            }),
        // What was plugged in at start, the keyboards held back, a stick in the way.
        notices: crate::notices(device, private, view, show, sheet_up)
            .into_iter()
            .map(|(text, stays)| Notice {
                text: Shown::made(text),
                stays: match stays {
                    crate::Stays::Closed(p) => Stays::Closed((d.lift)(p)),
                    crate::Stays::Escaped(p) => Stays::Escaped((d.lift)(p)),
                    crate::Stays::Warns => Stays::Warns,
                },
            })
            .collect(),
        keyboard_button: None,
        // The Pi's Home's head stands in the top app bar's place; its mode pill opens the mode
        // sheet as the bar's does.
        head: (small && home).then(|| {
            faraday_present::help::head(
                view,
                show,
                suffix,
                (d.press)(FramePress::ModeMenu),
                receiver_mark(&d, device, s).map(|tool| (tool.press, tool.tip)),
            )
        }),
        mode: Some(mode_sheet(
            &d,
            view,
            s,
            menu(faraday_kernel::FrameSheet::ModeMenu),
        )),
        start: Some(start_menu(
            &d,
            shown.device(),
            s,
            menu(faraday_kernel::FrameSheet::StartMenu),
        )),
        held: None,
    }
}

/// The bar's tools the frame owns: the ? where the page has a Guide page, and the mark a wireless
/// receiver leaves on every bar while it is attached.
fn bar_tools<'s, R, L>(
    d: &Declares<'_, R, L>,
    device: &State,
    view: &View<'_>,
    show: &Show<'s>,
    spot: (&'static str, bool),
) -> Vec<BarTool<'s, R>>
where
    R: Pressed,
    L: Fn(DevicePress) -> R + Copy,
{
    let mut tools: Vec<_> = crate::frame::guide_tool(view, show, spot.0, spot.1, d.lift)
        .into_iter()
        .collect();
    if let Some(mut mark) = receiver_mark(d, device, show.strings()) {
        mark.goes = u8::try_from(tools.len()).unwrap_or(u8::MAX);
        tools.push(mark);
    }
    tools
}

/// The mark of a wireless receiver other than Logitech's Bolt, while one is attached: a warning
/// icon named Wireless keyboard, whose press tells the reminder again (`docs/DESIGN.md` §4.1).
fn receiver_mark<'s, R, L>(
    d: &Declares<'_, R, L>,
    device: &State,
    s: &'static faraday_strings::Strings,
) -> Option<BarTool<'s, R>>
where
    R: Pressed,
    L: Fn(DevicePress) -> R + Copy,
{
    device.devices().check().receiver_marked().then(|| BarTool {
        icon: Icon::Warning.into(),
        tip: Shown::plain(s.tip_wireless_keyboard),
        row: Shown::plain(s.tip_wireless_keyboard),
        press: (d.lift)(DevicePress::Devices(faraday_devices::Press::ReceiverMark)),
        lit: false,
        goes: 0,
        folds: false,
    })
}

/// The destination lit while `nav`'s page is shown. A page lights its own destination; a tool
/// opened from Tools or Check lights the one it was opened from, whichever area holds it; a flow
/// with no destination of its own (New key, Spend, Sign a message) lights the one of the page it
/// was begun from, and of that page's own begun-from where it has none either.
fn lit<P: Places>(nav: &Pages<P>) -> Option<Place> {
    let shown = nav.shown();
    let tool = shown
        .device()
        .is_some_and(|p| !p.has_search() && !matches!(p, DevicePage::Files(_)));
    if tool
        && let Some(from @ (Place::Tools | Place::Check)) = nav.begun_of(shown).and_then(P::under)
    {
        return Some(from);
    }
    let mut page = shown;
    for _ in 0..4 {
        if let Some(place) = page.under() {
            return Some(place);
        }
        page = nav.begun_of(page)?;
    }
    None
}

/// Home's first actions beside the bar's search (`main`'s Home top row): the three tonal buttons
/// and the one Start button that stands for them where they do not fit.
fn ways<'s, R: Pressed, L>(
    d: &Declares<'_, R, L>,
    shown: Option<DevicePage>,
    s: &'static faraday_strings::Strings,
) -> WaysModel<'s, R> {
    use faraday_home::Press as H;
    // A way whose flow is on screen is dimmed and takes no press.
    let offered = |p: H| {
        if way_is_here(shown, &p) {
            Offered::No
        } else {
            (d.offered)(FramePress::Device(DevicePress::Home(p)))
        }
    };
    // The bar's pills are text only (F323).
    let button =
        |label: &'static str, p: H| ButtonModel::new(Shown::plain(label), Style::Tonal, offered(p));
    WaysModel {
        pills: vec![
            button(s.home_ways_new_short, H::Make),
            button(s.home_ways_restore_short, H::Restore),
            button(s.home_ways_spend_short, H::SpendBackup),
        ],
        start: ButtonModel::new(
            Shown::plain(s.home_ways_start),
            Style::Filled,
            (d.offered)(FramePress::StartMenu),
        ),
        pills_ok: true,
        raise: Some(Raise::Level),
    }
}

/// Whether something is held: Lock is offered while it is (`docs/FLOWS.md`, Lock).
fn held(view: &View<'_>) -> bool {
    view.facts.holds.any()
}

/// The top app bar's ⋮ and its rows (06 §4.5, S18): Settings on the navigation bar's windows and,
/// on the small panel off Home, Lock (while something is held) and Power off. The bar's tools and
/// Cancel are the pages' and flows' own; [`frame`] puts Add randomness over them.
fn more<'s, R: Pressed, L>(
    d: &Declares<'_, R, L>,
    view: &View<'s>,
    s: &'static faraday_strings::Strings,
    small: bool,
    open: bool,
) -> Option<More<'s, R>> {
    let row = |label: &'static str, p: FramePress| {
        MenuLine::Item(Shown::plain(label), (d.offered)(p), false)
    };
    let display = &view.facts.display;
    let mut last = Vec::new();
    if faraday_templates::screen::bar_window(
        display.width,
        display.height,
        display.dpi,
        faraday_present::window_by(view),
    ) {
        last.push(row(s.compact_settings, FramePress::Open(Place::Settings)));
    }
    if small {
        if held(view) {
            last.push(row(s.compact_lock, FramePress::Lock));
        }
        last.push(row(s.nav_power_off, FramePress::PowerOff));
    }
    // A compact window has the ⋮ whatever it holds: a flow's Cancel is its first row (DESIGN §4.1),
    // and the bar draws it only where a row or an overflowing tool is in it.
    if last.is_empty() && !faraday_present::compact_window(view) {
        return None;
    }
    Some(More {
        press: (d.press)(FramePress::More),
        tip: Shown::plain(s.nav_more),
        open,
        first: Vec::new(),
        last,
        close: (d.press)(FramePress::Back),
        close_label: Shown::plain(s.nav_close),
    })
}

/// The power button and its menu (F304): Lock (only while something is held), Restart (where the
/// computer offers it) and Power off, in that order, each with its icon.
fn power_menu<'s, R: Pressed, L>(
    d: &Declares<'_, R, L>,
    view: &View<'s>,
    s: &'static faraday_strings::Strings,
    open: bool,
) -> More<'s, R> {
    let mut rows = Vec::new();
    if held(view) {
        rows.push(MenuLine::Icon(
            Icon::Lock,
            Shown::plain(s.compact_lock),
            (d.offered)(FramePress::Lock),
        ));
    }
    if view.facts.abilities.restart_computer {
        rows.push(MenuLine::Icon(
            Icon::Restart,
            Shown::plain(s.power_restart),
            (d.offered)(FramePress::Restart),
        ));
    }
    rows.push(MenuLine::Icon(
        Icon::Power,
        Shown::plain(s.nav_power_off),
        (d.offered)(FramePress::PowerOff),
    ));
    More {
        press: (d.press)(FramePress::PowerMenu),
        tip: Shown::plain(s.tip_power),
        open,
        first: Vec::new(),
        last: rows,
        close: (d.press)(FramePress::Back),
        close_label: Shown::plain(s.nav_close),
    }
}

/// The stick pills a device draws while the backup flow on screen uses sticks (`main`'s
/// `device_pills`): the boot stick's, then one for each stick of the flow, the one the flow asks
/// for edged and the ones in lit. A stick is put in by hand, so no pill takes a press. In a strip
/// across the top, over every window: the bar of a flow keeps its title and Cancel alone. Faraday
/// Demo's sticks are folders in its host's strip, outside the app.
fn stick_pills<'s, R: Pressed>(
    device: &State,
    shown: Option<DevicePage>,
    view: &View<'s>,
    s: &'static faraday_strings::Strings,
) -> Option<PillsModel<'s, R>> {
    use faraday_port::values::Medium;
    use faraday_stick_visit::{PillsFor, Wanted};
    use faraday_templates::screen::StripPill;
    if !view.facts.abilities.names_sticks
        || !matches!(
            shown,
            Some(DevicePage::Wallets(faraday_wallets_area::Page::BackupFlow))
        )
    {
        return None;
    }
    let wanted = device.wallets.backup_sticks()?;
    let listed = &view.facts.sticks.listed;
    let lit = device.wallets.backup_sticks_in(listed);
    let all = faraday_stick_visit::pills(&PillsFor {
        sticks: listed,
        folders: false,
        wanted: Some(Wanted {
            count: wanted.count,
            now: wanted.now,
        }),
        pulling: false,
        asks_out: false,
        lit: &lit,
    });
    let card = matches!(view.facts.medium, Medium::SdCard);
    let pills = all
        .iter()
        .map(|p| {
            let name = if p.n == 1 {
                Text::of(if card {
                    s.backup_flow_pill_boot_card
                } else {
                    s.stick_pill_boot
                })
            } else {
                let word = if card {
                    s.backup_flow_pill_card_or_stick
                } else {
                    s.backup_flow_pill_stick
                };
                Text::fill(s.backup_flow_pill, &[word, &p.n.to_string()])
            };
            let state = if p.inserted {
                s.stick_pill_inserted
            } else {
                s.stick_pill_out
            };
            StripPill {
                n: p.n.saturating_sub(1),
                state: if p.inserted {
                    StickState::Inserted
                } else if p.asked {
                    StickState::Asked
                } else {
                    StickState::Quiet
                },
                long: Shown::made(Text::fill(s.stick_pill_state, &[name.as_str(), state])),
                short: Shown::made(name),
                number: Shown::made(Text::of(&p.n.to_string())),
                offered: Offered::No,
            }
        })
        .collect::<Vec<_>>();
    Some(PillsModel {
        pills,
        place: PillsPlace::Strip,
    })
}

/// Whether the flow of a way is the one on screen: its row is off in the menu, so New wallet never
/// begins a second one inside the first (`main`'s `way_is_here`).
fn way_is_here(shown: Option<DevicePage>, way: &faraday_home::Press) -> bool {
    use faraday_home::Press as H;
    use faraday_wallets_area::Page as W;
    matches!(
        (shown, way),
        (Some(DevicePage::Wallets(W::Create)), H::Make)
            | (Some(DevicePage::Wallets(W::Restore)), H::Restore)
            | (Some(DevicePage::Wallets(W::SpendBackup)), H::SpendBackup)
    )
}

/// Home's Start menu (`docs/HOME.md` §6): New wallet, Restore and Spend from a backup, a popup
/// under the button at every window size; the way whose flow is on screen is off, with its reason.
fn start_menu<'s, R: Pressed, L>(
    d: &Declares<'_, R, L>,
    shown: Option<DevicePage>,
    s: &'static faraday_strings::Strings,
    open: bool,
) -> More<'s, R> {
    use faraday_home::Press as H;
    let row = |label: &'static str, p: H| {
        if way_is_here(shown, &p) {
            MenuLine::Off(Shown::plain(label), Shown::plain(s.home_ways_open_here))
        } else {
            MenuLine::Item(
                Shown::plain(label),
                (d.offered)(FramePress::Device(DevicePress::Home(p))),
                false,
            )
        }
    };
    let rows = vec![
        row(s.home_ways_new_short, H::Make),
        row(s.home_ways_restore_short, H::Restore),
        row(s.home_ways_spend_short, H::SpendBackup),
    ];
    More {
        press: (d.press)(FramePress::StartMenu),
        tip: Shown::plain(s.home_ways_start),
        open,
        first: Vec::new(),
        last: rows,
        close: (d.press)(FramePress::Back),
        close_label: Shown::plain(s.nav_close),
    }
}

/// A mode's name as the pill and the sheet read it.
fn mode_name(s: &'static faraday_strings::Strings, index: u8) -> &'static str {
    match index {
        0 => s.mode_demo,
        1 => s.wallet_mainnet,
        2 => s.wallet_testnet,
        3 => s.wallet_signet,
        _ => s.wallet_regtest,
    }
}

/// The mode pill, off mainnet (`docs/MODES.md` §3): the mode's name, Practice with its network on
/// the wide layout; the small arrow after it only with the sidebar.
fn mode_pill<'s, R: Pressed, L>(
    d: &Declares<'_, R, L>,
    view: &View<'s>,
    s: &'static faraday_strings::Strings,
    sidebar: bool,
) -> Option<ModePill<'s, R>> {
    let index = view.mode.index();
    if index == 1 {
        return None;
    }
    let label = if view.mode.practice && !faraday_present::compact_window(view) {
        s.mode_demo_pill
    } else {
        mode_name(s, index)
    };
    Some(ModePill {
        label: Shown::plain(label),
        press: (d.press)(FramePress::ModeMenu),
        arrow: sidebar,
    })
}

/// The mode sheet (`docs/MODES.md` §3): a row for each mode the app offers, in the order of
/// `Mode::index`, the one in use ticked; a press on another asks (the Lock sheet, which always
/// asks), and Not now puts the sheet away.
fn mode_sheet<'s, R: Pressed, L>(
    d: &Declares<'_, R, L>,
    view: &View<'s>,
    s: &'static faraday_strings::Strings,
    open: bool,
) -> More<'s, R> {
    let in_use = view.mode.index();
    let rows = (0..=4u8)
        .filter(|&i| view.mode.offered.has(i))
        .map(|i| {
            let offered = (d.offered)(FramePress::Mode(i));
            // Practice names the network it stands on, muted, as `main` shows it.
            if i == 0 {
                MenuLine::Valued(
                    Shown::plain(s.mode_demo),
                    Shown::plain(s.wallet_testnet),
                    offered,
                    i == in_use,
                )
            } else {
                MenuLine::Item(Shown::plain(mode_name(s, i)), offered, i == in_use)
            }
        })
        .collect();
    More {
        press: (d.press)(FramePress::ModeMenu),
        tip: Shown::plain(s.mode_sheet_title),
        open,
        first: Vec::new(),
        last: rows,
        close: (d.press)(FramePress::Back),
        close_label: Shown::plain(s.mode_not_now),
    }
}
