use faraday_kernel::Message;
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
    /// The restart's answer.
    #[withheld]
    Restarted(Result<(), Reason>),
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
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Restart from the stick.
    Restart,
    /// Read the holds again, dropping Continue anyway.
    CheckAgain,
    /// Let every hold through but a virtual machine.
    ContinueAnyway,
}
