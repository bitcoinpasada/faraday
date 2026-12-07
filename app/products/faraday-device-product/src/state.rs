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
    /// The wide window's on-screen keyboard is up, from its button (`docs/DESIGN.md` §4.3).
    #[lock(session)]
    osk_up: bool,
    /// The key whose row stands open on a page, its details in the page's second pane
    /// (`docs/SESSION-PANE.md` §2).
    #[lock(session)]
    open_row: OpenRow,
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
            osk_up: false,
            open_row: OpenRow::default(),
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

    /// Whether the wide window's keyboard is up, from its button.
    #[must_use]
    pub fn osk_up(&self) -> bool {
        self.osk_up
    }

    pub(crate) fn toggle_osk(&mut self) {
        self.osk_up = !self.osk_up;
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
