//! Where the guide opens: the one function from the page on show (and a flow's open step) to a
//! guide key (`docs/GUIDE-IN-APP.md` section 1.2).

use faraday_kernel::View;

use crate::{DeviceApp, Page};

/// The guide key of a page: its lead section, or none where the page has no guide page (the
/// contents open then). An exhaustive match over every page of the app, so a page added fails to
/// build until it names its place in the guide.
pub(crate) fn guide_key(page: Page, view: &View<'_>) -> &'static str {
    match page {
        Page::Device(page) => faraday_device::frame::page_key(page, view),
        Page::Vaults(page) => faraday_device::frame::vaults_key(page),
        Page::Settings(page) => faraday_device::frame::settings_key(page),
        // The failed self-test is no place the guide has a page for.
        Page::SelfTestFailed => "",
    }
}

/// Where the guide stands for the page on show: the open step's own section where the page's flow
/// has one, else the page's lead section, else the contents; and whether the page leaves the
/// supporting pane's place free (the backup flow's board and the dice column keep it, so Guide is
/// the sheet there, `docs/LAYOUT.md` section 6). The ? and the root's follows both read it, so
/// they never disagree.
pub(crate) fn guide_spot(app: &DeviceApp, shown: Page, view: &View<'_>) -> (&'static str, bool) {
    let (part, keeps) = match shown {
        Page::Device(page) => (app.device().guide_part(page), app.device().keeps_pane(page)),
        _ => (None, false),
    };
    let key = part.unwrap_or_else(|| guide_key(shown, view));
    (faraday_device::frame::guide_resolve(key), !keeps)
}
