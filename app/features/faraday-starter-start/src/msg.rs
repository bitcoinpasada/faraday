use faraday_kernel::{FrameSheet, Message, Public};
use faraday_port::Text;
use faraday_port::system::Reason;
use faraday_present::Pressed;

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
    /// What the window's adapter reports the screen is shared with.
    Shared {
        /// A wireless display shows the screen.
        wireless_display: bool,
        /// A remote session shows the screen.
        remote_session: bool,
    },
    /// Home's restart, or the page's: the Restart sheet asks once where the restart goes.
    Ask(RestartTo),
    /// The restart's answer, for the restart it was asked of.
    #[withheld]
    Restarted(RestartTo, Result<(), Reason>),
}

/// Where a restart goes (§3.1, §7.3).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum RestartTo {
    /// The firmware's settings.
    Firmware,
    /// The attached Faraday stick.
    Stick,
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// A TV or KVM switch let through until the app is closed, by id: Home is told too.
    LetThrough(Text),
    /// The restart from the stick did not happen: Home offers its other way.
    RestartFailed,
    /// The Restart sheet comes up, or with `None` is put away (06 §4.4).
    Front(Option<FrameSheet>),
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Restart from the stick, on the page: the Restart sheet asks first.
    Restart,
    /// Restart, on the sheet: the restart is asked of the computer.
    RestartNow,
    /// Cancel, on the sheet: it goes away and nothing restarts.
    CancelRestart,
    /// Read the holds again, dropping Continue anyway.
    CheckAgain,
    /// Let every hold through but a virtual machine.
    ContinueAnyway,
}
