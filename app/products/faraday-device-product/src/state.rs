use faraday_kernel::{AtLock, Frame};

use crate::Page;

/// The device app's `App` (06 §4.1).
#[derive(AtLock)]
pub struct DeviceApp {
    #[lock(kept)]
    device: faraday_device::State,
    #[lock(public)]
    frame: Frame<Page>,
    /// The on-screen keyboard's Shift and symbol layer (04 §12.6.7, K20).
    #[lock(session)]
    osk_shift: bool,
    #[lock(session)]
    osk_symbols: bool,
    /// The key whose row stands open on a page, its details in the page's second pane
    /// (`docs/SESSION-PANE.md` §2).
    #[lock(session)]
    open_row: OpenRow,
    /// The page the wide window's keyboard button brought the keyboard up on, if it is up
    /// (04 §12.6.7, K20); it is put away by leaving that page.
    #[lock(session)]
    keyboard_up: KeyboardUp,
}

/// Where the wide window's keyboard stands up: on this page only. A lock puts it away.
#[derive(Default)]
pub(crate) enum KeyboardUp {
    /// The keyboard is not up.
    #[default]
    Away,
    /// Up on this page.
    On(Page),
}

impl faraday_kernel::AtLock for KeyboardUp {
    fn holds(&self) -> faraday_kernel::Holds {
        faraday_kernel::Holds::NONE
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = KeyboardUp::Away;
    }
}

/// The session pane's row that stands open, and the page it was opened on: the frame keeps it,
/// and its details show only while that page is shown. A lock closes it.
#[derive(Default)]
pub(crate) enum OpenRow {
    /// No row stands open.
    #[default]
    Closed,
    /// This key's row stands open on this page.
    On(Page, faraday_kernel::KeyId),
}

impl faraday_kernel::AtLock for OpenRow {
    fn holds(&self) -> faraday_kernel::Holds {
        faraday_kernel::Holds::NONE
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = OpenRow::Closed;
    }
}

impl DeviceApp {
    /// A build of the scope: the device composite and a frame showing Home.
    pub(crate) fn new(device: faraday_device::State) -> DeviceApp {
        DeviceApp {
            device,
            frame: Frame::new(Page::Device(faraday_device::Page::Home)),
            osk_shift: false,
            osk_symbols: false,
            open_row: OpenRow::default(),
            keyboard_up: KeyboardUp::default(),
        }
    }

    /// The device app's state.
    #[must_use]
    pub fn device(&self) -> &faraday_device::State {
        &self.device
    }

    /// The frame around the pages.
    #[must_use]
    pub fn frame(&self) -> &Frame<Page> {
        &self.frame
    }

    /// The on-screen keyboard's layers: Shift and the symbol layer.
    #[must_use]
    pub fn osk_layers(&self) -> (bool, bool) {
        (self.osk_shift, self.osk_symbols)
    }

    pub(crate) fn toggle_shift(&mut self) {
        self.osk_shift = !self.osk_shift;
    }

    pub(crate) fn toggle_symbols(&mut self) {
        self.osk_symbols = !self.osk_symbols;
    }

    /// Whether the keyboard button has the keyboard up on the page shown.
    #[must_use]
    pub fn keyboard_up(&self) -> bool {
        matches!(self.keyboard_up, KeyboardUp::On(page) if page == self.frame.nav().shown())
    }

    pub(crate) fn put_keyboard_away(&mut self) {
        self.keyboard_up = KeyboardUp::Away;
    }

    pub(crate) fn toggle_keyboard(&mut self) {
        self.keyboard_up = if self.keyboard_up() {
            KeyboardUp::Away
        } else {
            KeyboardUp::On(self.frame.nav().shown())
        };
    }

    /// The key whose row stands open on the page shown, if one does.
    #[must_use]
    pub fn open_row(&self) -> Option<faraday_kernel::KeyId> {
        match self.open_row {
            OpenRow::On(page, key) if page == self.frame.nav().shown() => Some(key),
            _ => None,
        }
    }

    /// A press on a key's row: its details open on the page shown, in place of another row's;
    /// a second press on the same row closes them.
    pub(crate) fn press_row(&mut self, key: faraday_kernel::KeyId) {
        self.open_row = if self.open_row() == Some(key) {
            OpenRow::Closed
        } else {
            OpenRow::On(self.frame.nav().shown(), key)
        };
    }

    /// Back over an open row's details: they close, and the page stays. Says whether they stood.
    pub(crate) fn close_row(&mut self) -> bool {
        let open = self.open_row().is_some();
        self.open_row = OpenRow::Closed;
        open
    }

    pub(crate) fn parts(&mut self) -> (&mut faraday_device::State, &mut Frame<Page>) {
        (&mut self.device, &mut self.frame)
    }
}
