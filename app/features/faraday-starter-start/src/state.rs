//! The Start page's state, and what `update` and `present` both read of it: the stick attached
//! and the holds now (spec 01 §5: a `present` module never names `update`).

use faraday_kernel::{AtLock, View};
use faraday_port::Text;
use faraday_port::system::{Bus, Disk};

use crate::RestartTo;
use crate::hold::{Hold, Shared, holds};

#[derive(AtLock)]
/// The feature's own state.
pub struct State {
    /// The TVs and KVM switches let through until the app is closed, by id.
    #[lock(public)]
    pub(crate) let_through: Vec<Text>,
    /// A wireless display shows the screen, as last reported.
    #[lock(public)]
    pub(crate) wireless_display: bool,
    /// A remote session shows the screen, as last reported.
    #[lock(public)]
    pub(crate) remote_session: bool,
    /// Continue anyway was pressed on a wireless display or a remote session.
    #[lock(public)]
    pub(crate) anyway: bool,
    /// A restart was asked and has not answered.
    #[lock(public)]
    pub(crate) restarting: bool,
    /// Why the last restart did not happen.
    #[lock(public)]
    pub(crate) failed: Option<Text>,
    /// The restart the Restart sheet asks about, while it is up.
    #[lock(public)]
    pub(crate) sheet: Option<RestartTo>,
}

impl State {
    /// The holds now.
    pub(crate) fn held(&self, view: &View<'_>) -> Vec<Hold> {
        holds(
            &view.facts.system.concerns,
            &self.let_through,
            Shared {
                wireless_display: self.wireless_display,
                remote_session: self.remote_session,
            },
            self.anyway,
        )
    }
}

/// The Faraday stick attached by USB, if any.
pub(crate) fn stick<'a>(view: &'a View<'_>) -> Option<&'a Disk> {
    view.facts
        .system
        .disks
        .iter()
        .find(|d| d.bus == Bus::Usb && d.faraday.is_some())
}
