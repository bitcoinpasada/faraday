use faraday_kernel::{Line, Refused, SelfTest, Show, View, Worded};
use faraday_organisms::menu::MenuLine;
use faraday_organisms::nav::WaysModel;
use faraday_organisms::nav::{
    Badge, Dest, More, NavModel, RailButton, RailModel, Raise, SidebarModel, TopBarModel,
};
use faraday_organisms::{ButtonModel, Icon, NameSuffix, Offered, Pressed, Shown, Style};
use faraday_port::values::Anchor;
use faraday_power::Power;
use faraday_present::aids::{Aids, Hands};
use faraday_present::{Present, SearchPress, offer};
use faraday_strip::Strip;
use faraday_templates::menu_page::FindModel;
use faraday_templates::screen::{FrameModel, Nav, Notice, SIDEBAR_W, Side, Stays, nav_of};

use crate::{Body, Msg, Online, OnlineApp, Over, Page, Press, Refusal};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Refusal::Device(r) => r.words(show),
            Refusal::Strip(r) => r.words(show),
        }
    }
}

impl Refused for Refusal {}

/// Whether the self-test failed: the frame then draws its page alone (06 §7).
pub fn self_test_failed(view: &View<'_>) -> bool {
    matches!(view.facts.selftest, SelfTest::Failed(_))
}

/// The page the online app's `Nav` shows; an owner's is the product's to present (06 §4.2). A
/// failed self-test shows its page whatever the `Nav` holds: nothing else is drawn, so no other
/// hit target exists (06 §7).
pub fn shown(app: &OnlineApp, view: &View<'_>) -> Page {
    if self_test_failed(view) {
        Page::SelfTestFailed
    } else {
        app.frame().nav().shown()
    }
}

/// The destinations of the online app (06 §4.3), in the bar's order. Transfer is not one.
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

/// The page a destination opens.
fn dest_page(dest: Dest_) -> Page {
    use faraday_device::Page as D;
    match dest {
        Dest_::Home => Page::Device(D::Home),
        Dest_::Check => Page::Device(D::CHECK),
        Dest_::Wallets => Page::Device(D::WALLETS),
        Dest_::Files => Page::Device(D::FILES),
        Dest_::Vaults => Page::Vaults(faraday_kernel::vaults::Page::Vaults),
        Dest_::Tools => Page::Device(D::TOOLS),
        Dest_::Settings => Page::Settings(faraday_kernel::settings::Page::Settings),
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
        Page::Device(D::Keys(_) | D::Signing(_)) | Page::Transfer | Page::SelfTestFailed => None,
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

/// Home's first actions beside the bar's search: the three tonal buttons and the one Start button
/// that stands for them where they do not fit.
fn ways<'s, R: Pressed>(
    app: &'s OnlineApp,
    view: &View<'s>,
    s: &'static faraday_strings::Strings,
    lift: fn(Press) -> R,
) -> WaysModel<'s, R> {
    use faraday_home::Press as H;
    let offered = |p: H| {
        let press = Press::Device(faraday_device::Press::Home(p));
        offer::<R, Online>(app, &Msg::from(press.clone()), lift(press), view)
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

/// The top app bar's ⋮ and its rows (06 §4.5): Settings on the navigation bar's windows and, on
/// the small panel off Home, Lock (while something is held) and Power off.
fn more<'s, R: Pressed>(
    app: &'s OnlineApp,
    view: &View<'s>,
    s: &'static faraday_strings::Strings,
    small: bool,
    lift: fn(Press) -> R,
) -> Option<More<'s, R>> {
    let row = |label: &'static str, p: Press| {
        MenuLine::Item(
            Shown::plain(label),
            offer::<R, Online>(app, &Msg::from(p.clone()), lift(p), view),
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
            Press::Open(dest_page(Dest_::Settings)),
        ));
    }
    if small && app.frame().nav().shown() != Page::Device(faraday_device::Page::Home) {
        let holds = view.facts.holds;
        if holds.kept || holds.typed || holds.session {
            last.push(row(s.compact_lock, Press::Lock));
        }
        last.push(row(s.nav_power_off, Press::Power));
    }
    if last.is_empty() {
        return None;
    }
    Some(More {
        press: lift(Press::More),
        tip: Shown::plain(s.nav_more),
        open: app
            .frame()
            .sheets()
            .contains(&faraday_kernel::FrameSheet::Menu),
        first: Vec::new(),
        last,
        close: lift(Press::Back),
        close_label: Shown::plain(s.nav_close),
    })
}

/// The guide key of a page: its lead section, or none where the page has no guide page (the
/// contents open then). The Demo's own exhaustive match, over its own pages: the pages it shares
/// with the device name their keys in `faraday_device::frame`, and the transfer is its own.
fn guide_key(page: Page, view: &View<'_>) -> &'static str {
    match page {
        Page::Device(page) => faraday_device::frame::page_key(page, view),
        Page::Transfer => "transfer",
        Page::Vaults(page) => faraday_device::frame::vaults_key(page),
        Page::Settings(page) => faraday_device::frame::settings_key(page),
        Page::SelfTestFailed => "",
    }
}

/// Where the guide stands for the page on show: the open step's own section where the page's flow
/// has one, else the page's lead section, else the contents; and whether the page leaves the
/// supporting pane's place free (`docs/LAYOUT.md` section 6). The ? and the root's follows both
/// read it, so they never disagree.
#[must_use]
pub fn guide_spot(app: &OnlineApp, page: Page, view: &View<'_>) -> (&'static str, bool) {
    let (part, keeps) = match page {
        Page::Device(p) => (app.device().guide_part(p), app.device().keeps_pane(p)),
        _ => (None, false),
    };
    let key = part.unwrap_or_else(|| guide_key(page, view));
    (faraday_device::frame::guide_resolve(key), !keeps)
}

/// The frame's model, its presses lifted into the product's (06 §4.2): the navigation, the top
/// app bar and, on the wide layout, the bar's search. `sheet_up`: a sheet stands over the page.
pub fn frame_model<'s, R: Pressed>(
    app: &'s OnlineApp,
    find: Option<&FindModel<'s, SearchPress>>,
    sheet_up: bool,
    vault_flows: usize,
    view: &View<'s>,
    show: &Show<'s>,
    lift: fn(Press) -> R,
) -> FrameModel<'s, R> {
    let s = show.strings();
    if self_test_failed(view) {
        return FrameModel::alone(Shown::plain(s.nav_badge_many));
    }
    let page = shown(app, view);
    let here = under(page);
    // The tab lit: a flow keeps the tab it was opened from lit (WORKSPACE §16).
    let lit = lit(app.frame().nav());
    // A step that must not be left (a key being made) has no ⋮ and leads nowhere.
    let stays = matches!(page, Page::Device(p) if app.device().must_stay(p));
    // The navigation the window gets: the Pi's menu, the bar, the rail or the sidebar.
    let d = &view.facts.display;
    let nav = nav_of(d.width, d.height, d.dpi, faraday_present::window_by(view));
    // The small panel (compact and short) is the one the Pi's menu serves.
    let small = nav == Nav::Menu;
    // What waits on each destination, filled by the device composite for both products. The
    // flows in progress are the expanded rail's second badge alone.
    let badges = app.device().badges(view, vault_flows);
    let wide = nav == Nav::Sidebar;
    let dest_of = |(dest, icon, label): (Dest_, Icon, &'static str)| {
        let press = Press::Open(dest_page(dest));
        let (badge, flows) = dest.tab().map_or((Badge::None, 0), |tab| badges.of(tab));
        Dest {
            icon: icon.into(),
            label: Shown::plain(label),
            offered: offer::<R, Online>(app, &Msg::from(press.clone()), lift(press), view),
            current: lit == Some(dest),
            badge,
            flows: if wide { flows } else { 0 },
            // The bar keeps five destinations; Check and Settings are the rail's.
            bar: !matches!(dest, Dest_::Check | Dest_::Settings),
        }
    };
    // Guide in the rail and the sidebar, under the divider, opens as the bar's ? does.
    let spot = guide_spot(app, page, view);
    let guide_dest = || {
        let press = Press::Device(faraday_device::frame::guide_open(view, spot.0, spot.1));
        Dest {
            icon: Icon::Help.into(),
            label: Shown::plain(s.compact_guide),
            offered: offer::<R, Online>(app, &Msg::from(press.clone()), lift(press), view),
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
    let scan_press = || faraday_device::frame::scan_open(view).map(Press::Device);
    // The rail and the sidebar carry the destinations, so the foot's bar has none; the Pi's Home
    // is the menu of places, so no bar there either.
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
                button: scan_press().map(|p| RailButton {
                    icon: Icon::Scan,
                    label: Shown::plain(s.home_scan),
                    press: lift(p),
                }),
                mark: true,
            };
            (Vec::new(), Side::Rail(rail))
        }
        Nav::Sidebar => {
            let sidebar = SidebarModel {
                w: SIDEBAR_W,
                suffix: NameSuffix::Demo,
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
                    offered: scan_press().map_or(Offered::No, |p| Offered::Yes(lift(p))),
                    chosen: false,
                    icon: Some(Icon::Scan),
                },
                lock_held: None,
            };
            (Vec::new(), Side::Sidebar(sidebar))
        }
        Nav::Menu if page == Page::Device(faraday_device::Page::Home) => (Vec::new(), Side::None),
        Nav::Menu | Nav::Bar => (all.iter().copied().map(dest_of).collect(), Side::None),
    };
    let title = match here {
        Some(Dest_::Home) => s.compact_home,
        Some(Dest_::Check) => s.compact_check,
        Some(Dest_::Wallets) => s.compact_wallets,
        Some(Dest_::Files) => s.compact_files,
        Some(Dest_::Vaults) => s.compact_vaults,
        Some(Dest_::Tools) => s.compact_tools,
        Some(Dest_::Settings) => s.compact_settings,
        None => "",
    };
    // The one search is in the bar of every menu page, Home's first actions beside it.
    let search = find.map(|find| {
        find.bar_search(
            move |p| lift(Press::Device(faraday_device::Press::Find(p))),
            Some(ways(app, view, s, lift)),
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
            back: None,
            title: Shown::plain(title),
            pill_w: 0.0,
            item_name: false,
            in_sheet: false,
            under: None,
            right: f32::MAX,
            // The small panel's bar has no power button: Lock and Power off are the ⋮'s rows.
            power: (!small).then(|| (lift(Press::Power), Shown::plain(s.tip_power))),
            tools: faraday_device::frame::guide_tool(view, show, spot.0, spot.1, |p| {
                lift(Press::Device(p))
            })
            .into_iter()
            .collect(),
            more: if stays {
                None
            } else {
                more(app, view, s, small, lift)
            },
            cancel: None,
            choices: None,
            leave: None,
        },
        busy,
        search,
        side,
        keyboard: None,
        pills: None,
        tip: None,
        // The keyboards held back, a stick in the way (no list of what was plugged in at start is
        // told here).
        notices: faraday_device::notices(app.device(), device_page(page), view, show, sheet_up)
            .into_iter()
            .map(|(text, stays)| Notice {
                text: Shown::made(text),
                stays: match stays {
                    faraday_device::Stays::Closed(p) => Stays::Closed(lift(Press::Device(p))),
                    faraday_device::Stays::Escaped(p) => Stays::Escaped(lift(Press::Device(p))),
                    faraday_device::Stays::Warns => Stays::Warns,
                },
            })
            .collect(),
        keyboard_button: None,
        // The Pi's Home's head, as the device's, with DEMO; its mode pill opens Settings.
        head: (small && page == Page::Device(faraday_device::Page::Home)).then(|| {
            faraday_present::help::head(
                view,
                show,
                NameSuffix::Demo,
                lift(Press::Device(faraday_device::Press::Find(
                    SearchPress::Setting(faraday_present::help::MODE_CARD),
                ))),
            )
        }),
        held: None,
    }
}

/// The shown page's model; `None` when the shown page is an owner's, and for Transfer, which
/// nothing opens in this build.
pub fn body<'s>(app: &'s OnlineApp, view: &View<'s>, show: &Show<'s>) -> Option<Body<'s>> {
    match shown(app, view) {
        Page::Device(page) => {
            let body = faraday_device::body(app.device(), page, view, show);
            Some(Body::Device(Box::new(body)))
        }
        Page::SelfTestFailed => {
            Power::failed(app.device().power(), view, show).map(Body::SelfTestFailed)
        }
        Page::Transfer | Page::Vaults(_) | Page::Settings(_) => None,
    }
}

/// The sheets over the page, each with its anchor, the lowest first. The strip is not among
/// them: the product that roots the app builds it with `strip` from the aids of what its root
/// shows.
pub fn over<'s>(app: &'s OnlineApp, view: &View<'s>, show: &Show<'s>) -> Vec<(Anchor, Over<'s>)> {
    // A failed self-test draws its page alone: no sheet, the strip's included.
    if self_test_failed(view) {
        return Vec::new();
    }
    let mut over: Vec<(Anchor, Over<'s>)> = faraday_device::over(app.device(), view, show)
        .into_iter()
        .map(|(anchor, sheet)| (anchor, Over::Device(sheet)))
        .collect();
    over.extend(
        faraday_device::frame::sheets(app.device(), app.frame().sheets(), view, show)
            .into_iter()
            .map(|(anchor, sheet)| (anchor, Over::Frame(sheet))),
    );
    over
}

/// The strip along the window's foot, the one place it is built: it holds `aids`, those of what
/// the product's root shows (its top sheet, else its page, an owner's included), and the
/// strip's own presses are lifted into the root's by `lift`. `None` when the self-test failed,
/// which draws its page alone.
pub fn strip<'s, R: Pressed>(
    app: &'s OnlineApp,
    aids: Aids<'s, R>,
    lift: fn(faraday_strip::Press) -> R,
    view: &View<'s>,
    show: &Show<'s>,
) -> Option<faraday_strip::Hosted<'s, R>> {
    if self_test_failed(view) {
        return None;
    }
    Some(Strip::present(app.strip(), view, show).host(aids, lift))
}

impl<'s> Hands<'s, Press> for Body<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Body::Device(body) => body.aids(view, show).lifted(Press::Device),
            Body::Transfer(model) => {
                <faraday_transfer::Transfer as faraday_present::Present>::aids(model, view, show)
                    .lifted(Press::Transfer)
            }
            // The failed self-test stands in place of every page and offers no aid.
            Body::SelfTestFailed(model) => Aids::of_no_page(model),
        }
    }
}

impl<'s> Hands<'s, Press> for Over<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Over::Device(sheet) => sheet.aids(view, show).lifted(Press::Device),
            Over::Frame(faraday_device::frame::FrameSheetModel::Power(model)) => {
                <faraday_power::Power as faraday_present::Present>::aids(model, view, show)
                    .lifted(|p| Press::Device(faraday_device::Press::Power(p)))
            }
            Over::Frame(faraday_device::frame::FrameSheetModel::Devices(model)) => {
                <faraday_devices::Devices as faraday_present::Present>::aids(model, view, show)
                    .lifted(|p| Press::Device(faraday_device::Press::Devices(p)))
            }
            Over::Frame(faraday_device::frame::FrameSheetModel::Guide(model)) => {
                <faraday_guide_sheet::GuideSheet as faraday_present::Present>::aids(
                    model, view, show,
                )
                .lifted(|p| Press::Device(faraday_device::Press::Guide(p)))
            }
        }
    }
}

/// The device page `page` is, if it is one: the frame's stick notice reads its declaration.
fn device_page(page: Page) -> Option<faraday_device::Page> {
    match page {
        Page::Device(p) => Some(p),
        _ => None,
    }
}
