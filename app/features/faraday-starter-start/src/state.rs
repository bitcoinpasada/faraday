//! The Start page's state, and what `update` and `present` both read of it: the stick attached
//! and the holds now (spec 01 §5: a `present` module never names `update`).

use faraday_codec::qr::QrMatrix;
use faraday_kernel::{AtLock, View, Wiped};
use faraday_port::Text;
use faraday_port::system::{Bus, Disk};

use crate::RestartTo;
use crate::bitlocker::{Drive, KeyRead};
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
    /// The person said they have the other encryption product's rescue disk or password.
    #[lock(public)]
    pub(crate) rescue_confirmed: bool,
    /// The notes sheet was sent to print and has not answered.
    #[lock(public)]
    pub(crate) printing: bool,
    /// Why the last Print did not open its sheet.
    #[lock(public)]
    pub(crate) print_failed: Option<Text>,
    /// The item of concern the Let through sheet asks about, while it is up, by id.
    #[lock(public)]
    pub(crate) asking: Option<Text>,
    /// BitLocker on the system drive as last read: none where it was not read.
    #[lock(public)]
    pub(crate) drive: Option<Drive>,
    /// A BitLocker step is under way: the elevation prompt, then the step.
    #[lock(public)]
    pub(crate) stepping: bool,
    /// Why the last BitLocker step did not happen.
    #[lock(public)]
    pub(crate) step_failed: Option<Text>,
    /// The sheet is to carry the recovery key (F49): off until the person turns it on, until the
    /// app is closed.
    #[lock(public)]
    pub(crate) include_key: bool,
    /// The recovery key's read for the sheet.
    #[lock(public)]
    pub(crate) key_read: KeyRead,
    /// A sheet with the recovery key was opened in this run: the key is on paper, so the restart
    /// needs no hold (F136).
    #[lock(public)]
    pub(crate) key_printed: bool,
    /// The code of the guide's address for this computer, made when the Restart sheet first
    /// asks. Public: the address is the website's.
    #[lock(kept)]
    pub(crate) phone: Wiped<Option<QrMatrix>>,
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
