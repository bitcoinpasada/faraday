//! What `Root::frame` draws: the Starter's own page under its top app bar, or Faraday Demo's
//! whole screen while the Demo is the page shown (06 §4.2).

use faraday_kernel::{Show, View};
use faraday_online::OnlineApp;
use faraday_organisms::nav::HeadModel;
use faraday_organisms::{NameSuffix, Shown};
use faraday_port::values::Anchor;
use faraday_present::{Present, ScreenModel};
use faraday_starter::Page;
use faraday_strings::Strings;
use faraday_templates::screen::FrameModel;

use crate::{Body, DemoBody, DemoOver, DemoScreen, Over, Press, StarterApp};

/// The Starter's screen: the page its navigation shows, the composite's sheets over it, and the
/// top app bar with the page's name and its way back; Home's bar is the wordmark with Starter.
pub(crate) fn screen<'s>(
    app: &'s StarterApp,
    view: &View<'s>,
    show: &Show<'s>,
) -> ScreenModel<'s, Body<'s>, Over<'s>, Press> {
    let s = show.strings();
    let nav = app.frame.nav();
    let page = nav.shown();
    let mut frame = FrameModel::alone(Shown::plain(s.nav_badge_many));
    frame.top.title = Shown::plain(title(page, s));
    frame.top.back = nav.behind().map(|to| {
        faraday_present::way_back(
            Shown::plain(name(to, s)),
            Press::Outside(faraday_starter::Press::Back),
            show,
        )
    });
    if page == Page::Home {
        frame.head = Some(HeadModel {
            suffix: NameSuffix::Starter,
            pill: None,
            right: f32::MAX,
            receiver: None,
        });
    }
    ScreenModel {
        page: faraday_starter::anchor(page),
        frame,
        body: Body::Starter(faraday_starter::body(&app.starter, page, view, show)),
        over: faraday_starter::over(&app.starter, view, show)
            .into_iter()
            .map(|(anchor, sheet)| (anchor, Over::Starter(sheet)))
            .collect(),
        note: faraday_present::note_on(show),
        refused: faraday_present::refused_line(show),
        guide: None,
    }
}

/// The top app bar's title on a page: its destination's name, or the page's own on a page inside
/// a task (`docs/STARTER.md` §3.1d).
fn title(page: Page, s: &'static Strings) -> &'static str {
    match page {
        Page::Make(_) => s.starter_nav_make,
        Page::Tools => s.starter_nav_tools,
        _ => name(page, s),
    }
}

/// A page's name, as the way back to it says it.
fn name(page: Page, s: &'static Strings) -> &'static str {
    match page {
        Page::Home => s.starter_home,
        Page::Make(_) => s.starter_nav_make,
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

/// Faraday Demo's screen while it is the page shown: the online app's frame, the page its
/// navigation shows and the sheets over it, presented as Faraday Demo's product presents its own,
/// with no strip (the Starter's Demo has none).
pub(crate) fn demo_screen<'s>(
    app: &'s OnlineApp,
    settings: &'s faraday_settings::State,
    vaults: Option<&'s faraday_vaults::State>,
    view: &View<'s>,
    show: &Show<'s>,
) -> Option<DemoScreen<'s>> {
    use faraday_online::Page as P;
    let shown = faraday_online::shown(app, view);
    let (mut body, page) = match shown {
        P::Device(page) => (
            DemoBody::Online(faraday_online::body(app, view, show)?),
            faraday_device::anchor(page),
        ),
        // The settings owner holds which of its two pages is shown: the page is drawn from it.
        P::Settings(_) => (
            DemoBody::Settings(<faraday_settings::Settings as Present>::present(
                settings, view, show,
            )),
            faraday_settings::anchor(settings.page()),
        ),
        // The vault owner holds which of its pages is shown, as the settings owner does.
        P::Vaults(_) => {
            let model = <faraday_vaults::Vaults as Present>::present(vaults?, view, show);
            let anchor = faraday_vaults::anchor(&model);
            (DemoBody::Vaults(model), anchor)
        }
        P::SelfTestFailed => (
            DemoBody::Online(faraday_online::body(app, view, show)?),
            failed_anchor(),
        ),
        // Nothing opens Transfer in the Starter's Demo.
        P::Transfer => return None,
    };
    let mut over: Vec<(Anchor, DemoOver<'s>)> = Vec::new();
    // A vault page's own sheets sit under the app's.
    if let (P::Vaults(_), Some(vaults)) = (shown, vaults) {
        over.extend(
            faraday_vaults::sheets(vaults, view, show)
                .into_iter()
                .map(|(anchor, sheet)| (anchor, DemoOver::Vaults(sheet))),
        );
    }
    over.extend(
        faraday_online::over(app, view, show)
            .into_iter()
            .map(|(anchor, sheet)| (anchor, DemoOver::Online(sheet))),
    );
    // The menu pages have the one search; Set the time, the vaults and the flows have none.
    let find = faraday_device::find_model(
        app.device(),
        show,
        faraday_settings::found_cards(app.device().find().as_str(), show.strings()),
    );
    body.fill_find(&find);
    let menu = match shown {
        P::Device(page) => page.has_search(),
        P::Settings(_) => settings.page() == faraday_settings::Page::Settings,
        P::Vaults(_) => vaults.is_some_and(faraday_vaults::on_list),
        _ => false,
    };
    let sheet_up = !over.is_empty();
    // Settings' and the vaults' pages below their top page give their own way back: the owner
    // knows which of its pages is shown, and the navigation does not.
    let owned = match shown {
        P::Settings(_) => {
            faraday_settings::way_back(settings, show).map(|b| b.map(Press::Settings))
        }
        P::Vaults(_) => vaults
            .and_then(|vaults| faraday_vaults::way_back(vaults, view, show))
            .map(|b| b.map(Press::Vaults)),
        _ => None,
    };
    // Settings' open card names the bar on a compact window, where it stands alone.
    let owner_title = match shown {
        P::Settings(_) => {
            faraday_settings::bar_title(settings, show, faraday_present::compact_window(view))
        }
        _ => None,
    };
    Some(ScreenModel {
        page,
        frame: faraday_online::frame_model(
            app,
            menu.then_some(&find),
            (owned, owner_title),
            sheet_up,
            vaults.map_or(0, faraday_vaults::flows_in_progress),
            view,
            show,
            Press::App,
            |i| {
                Press::Settings(faraday_settings::Press::ModeAsk(
                    faraday_settings::ModeAsked::of_index(i),
                ))
            },
        ),
        body,
        over,
        note: faraday_present::note_on(show),
        refused: faraday_present::refused_line(show),
        // Guide beside the page, as the pane or the strip: the screen template places it.
        guide: faraday_device::frame::guide_beside(app.device(), view, show).map(|g| {
            (
                g.kind(),
                g.drawn(|p| Press::App(faraday_online::Press::Device(p))),
            )
        }),
    })
}

/// The failed self-test page names no anchor of its own: the power feature's first.
fn failed_anchor() -> Anchor {
    faraday_power::ANCHORS[0]
}
