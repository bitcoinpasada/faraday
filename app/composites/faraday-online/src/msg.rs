use faraday_kernel::{FrameSheet, Message, WalletId};
use faraday_present::Pressed;

use crate::Page;

/// A message the area's update takes.
#[derive(Message)]
pub enum Msg {
    /// A message from the device page.
    Device(faraday_device::Msg),
    /// A message from the strip page.
    Strip(faraday_strip::Msg),
    /// A message from the transfer page.
    Transfer(faraday_transfer::Msg),
    /// A press on a drawn hit.
    Press(Press),
    /// A frame sheet comes up or the top one goes (06 §4.4), from a child's `Out::Front`.
    Front(Option<FrameSheet>),
    /// A frame sheet is put away by name, whatever is over it.
    Away(FrameSheet),
    /// A page is shown (06 §4.3), from a destination or a child's `Out::Open`.
    Open(Page),
    /// A flow of the vault owner's on the shown page ended (`Top::VaultsBack`): the page behind is
    /// shown, as Back does.
    Leave,
    /// The wallet a load added first is shown on the Wallets page.
    ShowWallet(WalletId),
    /// A stick's visit shows Files: the page it leaves is kept, a flow page where a stick came in
    /// (the device's `Out::Visit`), any page where its button asked (`Out::VisitAsked`).
    Visit {
        /// A button of the page shown asked.
        asked: bool,
    },
    /// A key file Add a key's visit brought in loaded, and no flow takes its key (the device's
    /// `Out::KeyStands`): Wallets shows it.
    KeyStands,
    /// The device composite's last stick went (its `Out::Pulled`): with Files still shown, the
    /// vault file sealed for the visit is unlocked, named with the name Files shows it under.
    Pulled(Option<(faraday_kernel::FileId, faraday_text::Text)>),
    /// The device composite's camera on or off (its `Out::Camera`): the frame records the device
    /// app as the camera's holder while it is on, and the camera's facts go to it (06 §6.2).
    Camera(bool),
    /// A press on a row of the session pane (the device's `Out::Row`): its details open on the page
    /// shown, or close when they stand open.
    Row(faraday_kernel::session::Opened),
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
}

impl Msg {
    /// The window gained or lost the keyboard: the focus border follows.
    #[must_use]
    pub fn window_focus(on: bool) -> Msg {
        Msg::Strip(faraday_strip::Msg::Focus(on))
    }

    /// A file is dragged over the window, or no longer is: the drop edge follows.
    #[must_use]
    pub fn file_dragged(on: bool) -> Msg {
        Msg::Strip(faraday_strip::Msg::Dragged(on))
    }
}

impl From<Press> for Msg {
    /// A press reaches the app as itself: `update` puts the ⋮ menu away before it acts on any
    /// press (06 §4.5).
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

impl Msg {
    /// What a press other than the ⋮'s, Back and Forward does, as the message that does it.
    pub(crate) fn of_press(press: Press) -> Msg {
        match press {
            Press::Device(p) => Msg::Device(p.into()),
            Press::Strip(p) => Msg::Strip(p.into()),
            Press::Transfer(p) => Msg::Transfer(p.into()),
            Press::Open(page) => Msg::Open(page),
            Press::Power | Press::Restart => Msg::Device(faraday_device::Msg::Power(
                faraday_power::Msg::Show(faraday_power::Which::Power),
            )),
            Press::Lock => Msg::Device(faraday_device::Msg::Power(faraday_power::Msg::Lock {
                asks_first: true,
            })),
            Press::More
            | Press::PowerMenu
            | Press::ModeMenu
            | Press::StartMenu
            | Press::Back
            | Press::Forward
            | Press::Keyboard
            | Press::KeyboardShow
            | Press::KeyboardHide
            | Press::Shift
            | Press::ShiftOff
            | Press::Symbols => Msg::Press(press),
        }
    }
}

pub use faraday_kernel::Top as Out;

/// What a press on the online app's frame or page sends: the owners' presses are the product's
/// (06 §4.2). `Open` is a destination, `Back` the top bar's.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A press on the device page.
    Device(faraday_device::Press),
    /// A press on the strip page.
    Strip(faraday_strip::Press),
    /// A press on the transfer page.
    Transfer(faraday_transfer::Press),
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
    /// Steps back in the page history.
    Back,
    /// Steps forward in the page history.
    Forward,
    /// The wide bar's keyboard button: the on-screen keyboard comes up, or is put away.
    Keyboard,
    /// A one-column window's Show keyboard: up by hand, on the page shown.
    KeyboardShow,
    /// A one-column window's Hide keyboard: down until a field is pressed or the page is left.
    KeyboardHide,
    /// The on-screen keyboard's Shift: the next letter is a capital.
    Shift,
    /// A letter was typed on the on-screen keyboard with Shift on: Shift goes off.
    ShiftOff,
    /// The on-screen keyboard's symbol layer.
    Symbols,
}

impl Press {
    /// Whether the press is a fact a page lays, not a person's press: it puts no menu away.
    #[must_use]
    pub fn is_laid(&self) -> bool {
        matches!(self, Press::Device(p) if p.is_laid())
    }

    /// A press of the strip's own controls that a sheet up shields (Size and Samples). Not
    /// shielded: the stick pills, the Sticks menu that holds the ones the strip's width left no
    /// room for, and the row's panning that reaches them (a stick is put in or pulled whatever the
    /// app has up, the scanner with its camera on included); More and the aids of what is on show
    /// take presses over a sheet too (`docs/DESKTOP-HOST.md` §3).
    #[must_use]
    pub fn strip_own(&self) -> bool {
        use faraday_strip::{Menu, Press as S};
        let Press::Strip(p) = self else {
            return false;
        };
        match p {
            S::Size(_) | S::Tick(_) | S::All | S::Load | S::NotNow | S::Sheet => true,
            S::Menu(menu) => match menu {
                Menu::Size | Menu::Samples => true,
                Menu::Sticks | Menu::More | Menu::Rolls => false,
            },
            S::Stick(_) | S::Scroll(_) => false,
        }
    }
}
