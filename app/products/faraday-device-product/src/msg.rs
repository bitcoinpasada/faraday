use faraday_kernel::{FrameSheet, Message};
use faraday_present::Pressed;

use crate::Page;

/// The messages of the device product.
#[derive(Message)]
pub enum Msg {
    /// A message for the device app.
    Device(faraday_device::Msg),
    /// The app's own presses: Back and Forward.
    Press(AppPress),
    /// A frame sheet comes up or the top one goes (06 §4.4), from a child's `Out::Front`.
    Front(Option<FrameSheet>),
    /// A frame sheet is put away by name, whatever is over it.
    Away(FrameSheet),
    /// A page is shown (06 §4.3), from a destination or a child's `Out::Open`.
    Open(Page),
    /// A flow on the shown page ended (a child's `Out::Leave`): the page it was first begun from
    /// is shown (06 §4.3, F77 as amended).
    Leave,
    /// A key's or a held file's row of the session pane was pressed: its details open on the page
    /// shown, or close where they stand open.
    Row(faraday_kernel::session::Opened),
    /// A stick's visit shows Files: the page it leaves is kept, a flow page where a stick came in
    /// (the device's `Out::Visit`), any page where its button asked (`Out::VisitAsked`).
    Visit {
        /// A button of the page shown asked.
        asked: bool,
    },
    /// A key file Add a key's visit brought in loaded, and no flow takes its key (the device's
    /// `Out::KeyStands`): Wallets shows it.
    KeyStands,
    /// The visit's last stick went (the device's `Out::Pulled`): the flow page kept is shown
    /// again, while Files is still shown; with none kept, the vault file sealed for the visit is
    /// unlocked (`main`'s `visit_pulled`).
    Pulled(Option<(faraday_kernel::FileId, faraday_text::Text)>),
    /// A page short of a key asked for a vault's Unlock (`VaultAsk::UnlockAndBack`): the page
    /// shown is kept and Vaults is shown; the vault open, the page kept is shown again.
    UnlockAndBack,
    /// The vault is open, or its Unlock was left: the page kept by `UnlockAndBack` is shown again.
    UnlockDone,
    /// GPG's sign sheet asked for Set the time (`Top::SetTimeAndBack`): the page shown is kept
    /// to go back to, and Settings is shown (F63).
    SetTimeAndBack,
    /// Set the time is done (`Top::SetTimeDone`): the page kept by `SetTimeAndBack` is shown
    /// again, while Settings is still shown.
    SetTimeDone,
    /// The device composite's camera on or off (its `Out::Camera`): the frame records the device
    /// app as the camera's holder while it is on, and the camera's facts go to it (06 §6.2).
    Camera(bool),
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
            AppPress::Power | AppPress::Restart => Msg::Device(faraday_device::Msg::Power(
                faraday_power::Msg::Show(faraday_power::Which::Power),
            )),
            AppPress::Lock => Msg::Device(faraday_device::Msg::Power(faraday_power::Msg::Lock {
                asks_first: true,
            })),
            AppPress::More
            | AppPress::PowerMenu
            | AppPress::ModeMenu
            | AppPress::StartMenu
            | AppPress::Back
            | AppPress::Forward
            | AppPress::Keyboard
            | AppPress::KeyboardShow
            | AppPress::KeyboardHide
            | AppPress::Shift
            | AppPress::ShiftOff
            | AppPress::Symbols => Msg::Press(press),
        }
    }
}

/// What a press on the app's frame or the device composite's page sends (06 §4.2's
/// `device_app::Press`).
#[derive(Clone, PartialEq, Pressed)]
pub enum AppPress {
    /// A press on the device app.
    Device(faraday_device::Press),
    /// Opens a page.
    Open(Page),
    /// The power button's menu's Power off and the ⋮ menu's: the Power sheet.
    Power,
    /// The power button's menu's Restart: the Power sheet, which offers both.
    Restart,
    /// The top bar's power button: its menu comes up (Lock, Restart, Power off; F304).
    PowerMenu,
    /// The mode pill: the mode sheet comes up (`docs/MODES.md` §3).
    ModeMenu,
    /// Home's Start button: its menu comes up under it (06 §4.5).
    StartMenu,
    /// The ⋮ menu's Lock: the Lock sheet, which asks first.
    Lock,
    /// The top bar's ⋮: the menu comes up (06 §4.5).
    More,
    /// Goes back.
    Back,
    /// Goes forward.
    Forward,
    /// The wide window's keyboard button: brings the on-screen keyboard up or puts it away.
    Keyboard,
    /// The small panel's Show keyboard: up by hand, on the page shown.
    KeyboardShow,
    /// The small panel's Hide keyboard: down until a field is pressed or the page is left.
    KeyboardHide,
    /// The on-screen keyboard's Shift: the next letter is a capital.
    Shift,
    /// A letter was typed on the on-screen keyboard with Shift on: Shift goes off.
    ShiftOff,
    /// The on-screen keyboard's symbol layer.
    Symbols,
}

/// One variant per top state's press (`Root::Press`, 06 §4.2).
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A press on the Settings page.
    Settings(faraday_settings::Press),
    /// A press on the session pane.
    Session(faraday_session::Press),
    /// A press in the vault area.
    Vaults(faraday_vaults::Press),
    /// A press on a part of the app.
    App(AppPress),
}
