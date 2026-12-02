use faraday_kernel::{FrameSheet, Message};
use faraday_present::Pressed;

use crate::Page;

#[derive(Message)]
pub enum Msg {
    Device(faraday_device::Msg),
    /// The app's own presses: Back and Forward.
    Press(AppPress),
    /// A frame sheet comes up or the top one goes (06 §4.4), from a child's `Out::Front`.
    Front(Option<FrameSheet>),
    /// A frame sheet is put away by name, whatever is over it.
    Away(FrameSheet),
    /// A page is shown (06 §4.3), from a destination or a child's `Out::Open`.
    Open(Page),
    /// Home's search field changed (from the composite's `Out::Search`): the bar shows it.
    Find {
        typed: faraday_text::Text,
        focused: bool,
    },
}

impl From<AppPress> for Msg {
    /// A press reaches the app as itself: `update` puts the ⋮ menu away before it acts on any
    /// press (06 §4.5, S17).
    fn from(press: AppPress) -> Msg {
        Msg::Press(press)
    }
}

impl Msg {
    /// What a press other than the ⋮'s, Back and Forward does, as the message that does it.
    pub(crate) fn of_press(press: AppPress) -> Msg {
        match press {
            AppPress::Device(p) => Msg::Device(p.into()),
            AppPress::Open(page) => Msg::Open(page),
            AppPress::Power => Msg::Device(faraday_device::Msg::Power(faraday_power::Msg::Show(
                faraday_power::Which::Power,
            ))),
            AppPress::Lock => Msg::Device(faraday_device::Msg::Power(faraday_power::Msg::Lock {
                asks_first: true,
            })),
            AppPress::More
            | AppPress::Back
            | AppPress::Forward
            | AppPress::Shift
            | AppPress::Symbols => Msg::Press(press),
        }
    }
}

/// What a press on the app's frame or the device composite's page sends (06 §4.2's
/// `device_app::Press`).
#[derive(Clone, PartialEq, Pressed)]
pub enum AppPress {
    Device(faraday_device::Press),
    Open(Page),
    /// The top bar's Power control and the ⋮ menu's Power off: the Power sheet.
    Power,
    /// The ⋮ menu's Lock: the Lock sheet, which asks first.
    Lock,
    /// The top bar's ⋮: the menu comes up (06 §4.5).
    More,
    Back,
    Forward,
    /// The on-screen keyboard's Shift: the next letter is a capital.
    Shift,
    /// The on-screen keyboard's symbol layer.
    Symbols,
}

/// One variant per top state's press (`Root::Press`, 06 §4.2).
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    Settings(faraday_settings::Press),
    Session(faraday_session::Press),
    Vaults(faraday_vaults::Press),
    App(AppPress),
}
