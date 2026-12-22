use faraday_kernel::{Show, View};
use faraday_online::OnlineApp;
use faraday_port::values::Anchor;
use faraday_present::aids::Hands;
use faraday_present::{Present, ScreenModel};

use crate::{Body, Over, Press};

/// What `Root::frame` draws: the frame, the page the navigation shows and the sheets over it.
pub(crate) fn screen<'s>(
    app: &'s OnlineApp,
    settings: &'s faraday_settings::State,
    vaults: Option<&'s faraday_vaults::State>,
    view: &View<'s>,
    show: &Show<'s>,
) -> Option<ScreenModel<'s, Body<'s>, Over<'s>, Press>> {
    use faraday_online::Page;
    let shown = faraday_online::shown(app, view);
    let (mut body, page) = match shown {
        Page::Device(page) => (
            Body::Online(faraday_online::body(app, view, show)?),
            faraday_device::anchor(page),
        ),
        // The settings owner holds which of its two pages is shown (Settings or Set the time):
        // the page is drawn from it, and the nav's page only says that Settings is the
        // destination.
        Page::Settings(_) => {
            let page = settings.page();
            (
                Body::Settings(<faraday_settings::Settings as Present>::present(
                    settings, view, show,
                )),
                faraday_settings::anchor(page),
            )
        }
        // The vault owner holds which of its pages is shown, as the settings owner does.
        Page::Vaults(_) => {
            let model = <faraday_vaults::Vaults as Present>::present(vaults?, view, show);
            let anchor = faraday_vaults::anchor(&model);
            (Body::Vaults(model), anchor)
        }
        Page::SelfTestFailed => (
            Body::Online(faraday_online::body(app, view, show)?),
            failed_anchor(),
        ),
        // Nothing opens Transfer in this build.
        Page::Transfer => return None,
    };
    let mut over: Vec<(Anchor, Over<'s>)> = Vec::new();
    // A vault page's own sheets sit under the app's.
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
        faraday_online::over(app, view, show)
            .into_iter()
            .map(|(anchor, sheet)| (anchor, Over::Online(sheet))),
    );
    // The strip holds the aids of what the root shows, its top sheet else its page: the one
    // place they are read, whichever page it is.
    let aids = match over.last() {
        Some((_, top)) => top.aids(view, show),
        None => body.aids(view, show),
    };
    if let Some(strip) = faraday_online::strip(
        app,
        aids,
        |p| Press::App(faraday_online::Press::Strip(p)),
        view,
        show,
    ) {
        // Where a preview of another size is shown the host draws the bar beside the frame.
        let strip = if view
            .facts
            .display
            .preview
            .is_some_and(|p| p.chosen.is_some())
        {
            strip.apart()
        } else {
            strip
        };
        over.push((faraday_strip::ANCHORS[0], Over::Strip(Box::new(strip))));
    }
    // The menu pages have the one search; Set the time, the vaults and the flows have none.
    let find = faraday_device::find_model(
        app.device(),
        show,
        faraday_settings::found_cards(app.device().find().as_str(), show.strings()),
    );
    body.fill_find(&find);
    let menu = match shown {
        Page::Device(page) => page.has_search(),
        Page::Settings(_) => settings.page() == faraday_settings::Page::Settings,
        Page::Vaults(_) => vaults.is_some_and(faraday_vaults::on_list),
        _ => false,
    };
    // The strip stands along the foot always: only its Samples sheet is a sheet up.
    let sheet_up = over.iter().any(|(_, o)| match o {
        Over::Strip(strip) => strip.sheet_open(),
        _ => true,
    });
    // Settings' and the vaults' pages below their top page give their own way back: the owner
    // knows which of its pages is shown, and the navigation does not.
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
    let mut frame = faraday_online::frame_model(
        app,
        menu.then_some(&find),
        (owned, owner_title),
        sheet_up,
        faraday_vaults::to_the_frame(vaults, matches!(shown, Page::Vaults(_))),
        view,
        show,
        Press::App,
        |i| {
            Press::Settings(faraday_settings::Press::ModeAsk(
                faraday_settings::ModeAsked::of_index(i),
            ))
        },
    );
    // The on-screen keyboard comes up by the wide bar's button, and by itself where a
    // smaller window is previewed.
    frame.keyboard = Some(app.osk().keyboard(
        |p| Press::App(faraday_online::osk_press(p)),
        Press::App(faraday_online::Press::Keyboard),
        show,
    ));
    Some(ScreenModel {
        page,
        frame,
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
