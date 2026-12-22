use faraday_device::nav::{Declares, Fill, FramePress, Place, Places};
use faraday_kernel::{Line, Refused, SelfTest, Show, View, Worded};
use faraday_organisms::nav::BackLink;
use faraday_organisms::{NameSuffix, Offered, Shown};
use faraday_port::values::Anchor;
use faraday_present::{Present, ScreenModel, SearchPress, offer};
use faraday_templates::menu_page::FindModel;
use faraday_templates::screen::{FrameModel, Keyboard};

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
    if let Some(vaults) =
        vaults.filter(|v| matches!(shown, Page::Vaults(_)) || faraday_vaults::seeds_asked(v))
    {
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
            faraday_vaults::to_the_frame(vaults, matches!(shown, Page::Vaults(_))),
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

/// The on-screen keyboard's Shift and symbol layer, as presses of the app.
fn osk_keys(app: &DeviceApp) -> faraday_organisms::keyboard::Keys {
    let (shift, symbols) = app.osk_layers();
    faraday_organisms::keyboard::Keys {
        shift,
        symbols,
        ..Default::default()
    }
}

/// The press the keyboard sends through the product: Shift, the symbol layer, the small panel's
/// Show and Hide each their own, and for a letter that turns Shift off, after the field's own
/// press, that (the letter itself is dropped here). Backspace and Done are the field's route.
fn osk_press(press: faraday_organisms::keyboard::OskPress) -> Press {
    use faraday_organisms::keyboard::OskPress;
    Press::App(match press {
        OskPress::Symbols => AppPress::Symbols,
        OskPress::Shift => AppPress::Shift,
        OskPress::Show => AppPress::KeyboardShow,
        OskPress::Hide => AppPress::KeyboardHide,
        OskPress::Char(_) | OskPress::Back | OskPress::Done => AppPress::ShiftOff,
    })
}

/// The page a destination opens.
fn dest_page(place: Place) -> Page {
    use faraday_device::Page as D;
    match place {
        Place::Home => Page::Device(D::Home),
        Place::Check => Page::Device(D::CHECK),
        Place::Wallets => Page::Device(D::WALLETS),
        Place::Files => Page::Device(D::FILES),
        Place::Vaults => Page::Vaults(faraday_vaults::Page::Vaults),
        Place::Tools => Page::Device(D::TOOLS),
        Place::Settings => Page::Settings(faraday_settings::Page::Settings),
    }
}

/// What a press of the device composite's is in the app's.
fn guide_press(press: faraday_device::Press) -> Press {
    Press::App(AppPress::Device(press))
}

impl Places for Page {
    fn of(place: Place) -> Page {
        dest_page(place)
    }

    fn under(self) -> Option<Place> {
        use faraday_device::Page as D;
        match self {
            Page::Device(D::Home) => Some(Place::Home),
            Page::Device(D::Checks(_)) => Some(Place::Check),
            Page::Device(D::Wallets(_)) => Some(Place::Wallets),
            Page::Device(D::Files(_)) => Some(Place::Files),
            Page::Device(D::Tools(_)) => Some(Place::Tools),
            Page::Vaults(_) => Some(Place::Vaults),
            Page::Settings(_) => Some(Place::Settings),
            Page::Device(D::Keys(_) | D::Signing(_)) | Page::SelfTestFailed => None,
        }
    }

    fn device(self) -> Option<faraday_device::Page> {
        match self {
            Page::Device(p) => Some(p),
            _ => None,
        }
    }
}

/// A press of the frame as the app's own.
fn app_press(press: FramePress) -> Press {
    let app = match press {
        FramePress::Open(place) => AppPress::Open(dest_page(place)),
        FramePress::Device(p) => AppPress::Device(p),
        FramePress::Back => AppPress::Back,
        FramePress::More => AppPress::More,
        FramePress::PowerMenu => AppPress::PowerMenu,
        FramePress::StartMenu => AppPress::StartMenu,
        FramePress::ModeMenu => AppPress::ModeMenu,
        FramePress::Lock => AppPress::Lock,
        FramePress::Restart => AppPress::Restart,
        FramePress::PowerOff => AppPress::Power,
        // A mode asked is the settings owner's press, wherever the sheet stands.
        FramePress::Mode(index) => {
            return Press::Settings(faraday_settings::Press::ModeAsk(
                faraday_settings::ModeAsked::of_index(index),
            ));
        }
    };
    Press::App(app)
}

/// The frame of the page shown: the navigation, the top app bar, the search, the notices that
/// stay and the busy line are the device composite's one fill (`faraday_device::nav`); this
/// declares how a press of the frame reaches the app, and adds the on-screen keyboard. `vault_flows`,
/// `owner_typing`, `owner_alone` and `owner_draws` are the vault owner's
/// (`faraday_vaults::to_the_frame`).
pub(crate) fn frame_model<'s>(
    app: &'s DeviceApp,
    find: Option<&FindModel<'s, SearchPress>>,
    owner: (Option<BackLink<'s, Press>>, Option<Shown<'s>>),
    sheet_up: bool,
    (vault_flows, owner_typing, owner_alone, owner_draws): (
        usize,
        Option<faraday_organisms::Typing>,
        bool,
        bool,
    ),
    view: &View<'s>,
    show: &Show<'s>,
) -> FrameModel<'s, Press> {
    let shown = app.frame().nav().shown();
    let offered = |p: FramePress| match p {
        FramePress::Mode(_) => Offered::Yes(app_press(p)),
        other => {
            let Press::App(ap) = app_press(other.clone()) else {
                return Offered::No;
            };
            offer::<Press, App>(app, &Msg::from(ap), app_press(other), view)
        }
    };
    let mut frame = faraday_device::nav::frame(
        Fill {
            device: app.device(),
            nav: app.frame().nav(),
            sheets: app.frame().sheets(),
            shown,
            declares: Declares {
                press: &app_press,
                offered: &offered,
                lift: guide_press,
            },
            suffix: NameSuffix::Offline,
            spot: crate::guide_key::guide_spot(app, shown, view),
            find,
            owner,
            sheet_up,
            vault_flows,
            owner_typing,
            owner_alone,
            owner_draws,
        },
        view,
        show,
    );
    let s = show.strings();
    frame.keyboard = Some(Keyboard {
        up: app.keyboard_up(),
        down: app.keyboard_down(),
        button: Some((Press::App(AppPress::Keyboard), Shown::plain(s.tip_keyboard))),
        rows: Some((
            Shown::plain(s.bar_menu_show_keyboard),
            Shown::plain(s.bar_menu_hide_keyboard),
        )),
        ..Keyboard::for_fields(Shown::plain(s.app_done), osk_keys(app), osk_press)
    });
    frame
}

#[cfg(test)]
mod tests {
    use faraday_app_test::TestView;
    use faraday_kernel::{Carried, Feature};
    use faraday_organisms::nav::Dest;
    use faraday_templates::screen::Side;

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
            let model = frame_model(
                &app,
                None,
                (None, None),
                false,
                (0, None, false, false),
                view,
                show,
            );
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
