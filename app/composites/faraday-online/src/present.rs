use faraday_device::nav::{Declares, Fill, FramePress, Place, Places};
use faraday_kernel::{Line, Refused, SelfTest, Show, View, Worded};
use faraday_organisms::nav::BackLink;
use faraday_organisms::{NameSuffix, Offered, Pressed, Shown};
use faraday_port::values::Anchor;
use faraday_power::Power;
use faraday_present::aids::{Aids, Hands};
use faraday_present::{Present, SearchPress, offer};
use faraday_strip::Strip;
use faraday_templates::menu_page::FindModel;
use faraday_templates::screen::FrameModel;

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

impl Places for Page {
    fn of(place: Place) -> Page {
        use faraday_device::Page as D;
        match place {
            Place::Home => Page::Device(D::Home),
            Place::Check => Page::Device(D::CHECK),
            Place::Wallets => Page::Device(D::WALLETS),
            Place::Files => Page::Device(D::FILES),
            Place::Vaults => Page::Vaults(faraday_kernel::vaults::Page::Vaults),
            Place::Tools => Page::Device(D::TOOLS),
            Place::Settings => Page::Settings(faraday_kernel::settings::Page::Settings),
        }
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
            Page::Device(D::Keys(_) | D::Signing(_)) | Page::Transfer | Page::SelfTestFailed => {
                None
            }
        }
    }

    fn device(self) -> Option<faraday_device::Page> {
        match self {
            Page::Device(p) => Some(p),
            _ => None,
        }
    }
}

/// A press of the frame as the online app's own; none for a mode asked, which is the settings
/// owner's.
fn app_press(press: FramePress) -> Option<Press> {
    Some(match press {
        FramePress::Open(place) => Press::Open(Page::of(place)),
        FramePress::Device(p) => Press::Device(p),
        FramePress::Back => Press::Back,
        FramePress::More => Press::More,
        FramePress::PowerMenu => Press::PowerMenu,
        FramePress::StartMenu => Press::StartMenu,
        FramePress::ModeMenu => Press::ModeMenu,
        FramePress::Lock => Press::Lock,
        FramePress::Restart => Press::Restart,
        FramePress::PowerOff => Press::Power,
        FramePress::Mode(_) => return None,
    })
}

/// The press the on-screen keyboard sends through the app: Shift, the symbol layer, Show and Hide
/// each their own, and for a letter that turns Shift off, after the field's own press, that.
#[must_use]
pub fn osk_press(press: faraday_organisms::keyboard::OskPress) -> Press {
    use faraday_organisms::keyboard::OskPress;
    match press {
        OskPress::Symbols => Press::Symbols,
        OskPress::Shift => Press::Shift,
        OskPress::Show => Press::KeyboardShow,
        OskPress::Hide => Press::KeyboardHide,
        OskPress::Char(_) | OskPress::Back | OskPress::Done => Press::ShiftOff,
    }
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
/// app bar and, on the wide layout, the bar's search are the device composite's one fill
/// (`faraday_device::nav`); this declares how a press of the frame reaches the app. `lift` is
/// the product's press for the online app's and `mode` its press that asks for a mode (the
/// settings owner's); `owner` is the way back and the title the owner of the page shown gives,
/// as the product has it. `sheet_up`: a sheet stands over the page. `vault_flows`,
/// `owner_typing`, `owner_alone` and `owner_draws` are the vault owner's
/// (`faraday_vaults::to_the_frame`).
#[expect(
    clippy::too_many_arguments,
    reason = "the frame's parts are the product's declaration (04 §12.6)"
)]
pub fn frame_model<'s, R: Pressed>(
    app: &'s OnlineApp,
    find: Option<&FindModel<'s, SearchPress>>,
    owner: (Option<BackLink<'s, R>>, Option<Shown<'s>>),
    sheet_up: bool,
    (vault_flows, owner_typing, owner_alone, owner_draws): (
        usize,
        Option<faraday_organisms::Typing>,
        bool,
        bool,
    ),
    view: &View<'s>,
    show: &Show<'s>,
    lift: fn(Press) -> R,
    mode: fn(u8) -> R,
) -> FrameModel<'s, R> {
    if self_test_failed(view) {
        return FrameModel::alone(Shown::plain(show.strings().nav_badge_many));
    }
    let page = shown(app, view);
    let press = |p: FramePress| match p {
        FramePress::Mode(i) => mode(i),
        other => lift(app_press(other).unwrap_or(Press::Back)),
    };
    let offered = |p: FramePress| match app_press(p.clone()) {
        Some(ap) => offer::<R, Online>(app, &Msg::from(ap.clone()), lift(ap), view),
        None => Offered::Yes(press(p)),
    };
    faraday_device::nav::frame(
        Fill {
            device: app.device(),
            nav: app.frame().nav(),
            sheets: app.frame().sheets(),
            shown: page,
            declares: Declares {
                press: &press,
                offered: &offered,
                lift: move |p| lift(Press::Device(p)),
            },
            suffix: NameSuffix::Demo,
            spot: guide_spot(app, page, view),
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
    )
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
            Over::Frame(faraday_device::frame::FrameSheetModel::WordList(model)) => {
                <faraday_word_list::WordList as faraday_present::Present>::aids(model, view, show)
                    .lifted(|p| Press::Device(faraday_device::Press::WordList(p)))
            }
        }
    }
}
