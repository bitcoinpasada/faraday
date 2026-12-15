//! The Start page's state, and what `update` and `present` both read of it: the stick attached
//! and the holds now (spec 01 §5: a `present` module never names `update`).

use faraday_codec::qr::QrMatrix;
use faraday_kernel::{AtLock, Public, View, Wiped};
use faraday_port::Text;
use faraday_port::system::{BitLocker, Bus, Computer, Disk, Os, Protection};

use crate::RestartTo;
use crate::hold::{Hold, Shared, holds};

/// What the Starter read of BitLocker on the system drive (§6.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Drive {
    /// Protection is on.
    On,
    /// Protection is suspended.
    Suspended,
    /// The drive is not protected.
    Off,
    /// Windows answered something that is none of these.
    Unknown,
}

impl Drive {
    /// What a read says: none where it was not read.
    pub(crate) fn of(read: Option<&BitLocker>) -> Option<Drive> {
        read.map(|b| match b.protection {
            Protection::On => Drive::On,
            Protection::Suspended => Drive::Suspended,
            Protection::None => Drive::Off,
            Protection::Unknown => Drive::Unknown,
        })
    }
}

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
    /// The notes sheet was not made or not printed.
    #[lock(public)]
    pub(crate) print_failed: bool,
    /// The item of concern the Let through sheet asks about, while it is up, by id.
    #[lock(public)]
    pub(crate) asking: Option<Text>,
    /// BitLocker on the system drive as last read: none where it was not read.
    #[lock(public)]
    pub(crate) bitlocker: Option<Drive>,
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

impl State {
    /// Whether BitLocker's state on this Windows computer is not known: not yet read, the read
    /// failed, or Windows gave an answer that is none of the three (§6.2).
    pub(crate) fn bitlocker_unread(&self, view: &View<'_>) -> bool {
        windows(view.facts.system.computer.as_ref())
            && self.bitlocker.is_none_or(|b| b == Drive::Unknown)
    }

    /// Whether the restart is a hold (F136): on Windows, BitLocker is on or not read, so Windows
    /// may ask for the recovery key at the next start. An unencrypted computer is held too: not
    /// knowing fails closed.
    pub(crate) fn restart_needs_key(&self, view: &View<'_>) -> bool {
        self.bitlocker_unread(view)
            || (windows(view.facts.system.computer.as_ref()) && self.bitlocker == Some(Drive::On))
    }
}

/// Whether the computer read is a Windows one.
fn windows(computer: Option<&Computer>) -> bool {
    computer.is_some_and(|c| c.os == Os::Windows)
}

/// The Faraday stick attached by USB, if any.
pub(crate) fn stick<'a>(view: &'a View<'_>) -> Option<&'a Disk> {
    view.facts
        .system
        .disks
        .iter()
        .find(|d| d.bus == Bus::Usb && d.faraday.is_some())
}
